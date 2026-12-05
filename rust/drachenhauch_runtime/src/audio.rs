//! Native Audio ueber **Kira** (cpal) -- das Audio-Backend von dhrt (loeste
//! 2026-06-13 raylib-Audio ab). Vorteil gegenueber raylib: ein eigener Audio-
//! Thread, vollstaendig vom Game-Loop entkoppelt (kein per-Frame-Refill ->
//! kein Stottern bei schweren Frames), echte Mixer-Tracks/Effekte, tweenbare
//! Lautstaerke/Pitch/Pan. MOD/XM via reinem Rust-Player (xmrs/xmrsplayer).
//! Eingebunden mit `--features graphics` (raylib bleibt fuer Fenster/Input).
//!
//! Audio-Output ist -- wie RND/MILLIS/Tween -- naturgemaess nicht
//! deterministisch golden-testbar; getestet wird die reine DSP-Mathematik
//! (resample/lofi/pendulum) + Argument-Validierung.
#![cfg(feature = "graphics")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use kira::sound::{Sound, SoundData};

use kira::{
    AudioManager, AudioManagerSettings, Decibels, Easing, Frame, Mix, Panning, Tween,
    clock::{ClockHandle, ClockSpeed, ClockTime},
    effect::{Effect, EffectBuilder},
    effect::filter::{FilterBuilder, FilterHandle},
    effect::reverb::{ReverbBuilder, ReverbHandle},
    effect::distortion::{DistortionBuilder, DistortionHandle},
    effect::compressor::{CompressorBuilder, CompressorHandle},
    effect::eq_filter::{EqFilterBuilder, EqFilterHandle, EqFilterKind},
    effect::panning_control::{PanningControlBuilder, PanningControlHandle},
    info::Info,
    listener::ListenerHandle,
    modulator::ModulatorId,
    modulator::lfo::{LfoBuilder, LfoHandle, Waveform},
    modulator::tweener::{TweenerBuilder, TweenerHandle},
    Mapping, StartTime, Value as KValue,
    sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings},
    sound::PlaybackState,
    sound::FromFileError,
    track::{MainTrackBuilder, SpatialTrackBuilder, SpatialTrackHandle, TrackBuilder, TrackHandle},
};

/// Echtzeit-Effektkette eines Mixer-Busses (Filter/Reverb/Delay). Die Effekte
/// haengen beim Bau am Track; die Handles steuern sie zur Laufzeit. Default =
/// neutral (Filter offen, Reverb/Delay-Mix 0).
struct BusFx {
    filter: FilterHandle,
    reverb: ReverbHandle,
    delay: Arc<DelayShared>,   // eigener Delay (Zeit zur Laufzeit aenderbar)
    distortion: DistortionHandle,
    compressor: CompressorHandle,
    eq: EqFilterHandle,
    panning: PanningControlHandle,
}

/// Ein Modulator: entweder ein LFO (schwingt von selbst) oder ein Tweener
/// (faehrt auf Kommando weich zu einem Zielwert). Beide liefern eine
/// `ModulatorId`, die sich an jeden Kira-Parameter binden laesst -- deshalb
/// teilen sie sich EINEN DH-Handle-Typ (`AUDIO_MOD`), und `AUDIO_MODULATE`
/// nimmt beide entgegen.
enum ModSlot {
    Lfo(LfoHandle),
    Tweener(TweenerHandle),
}

impl ModSlot {
    fn id(&self) -> ModulatorId {
        match self {
            ModSlot::Lfo(h) => h.id(),
            ModSlot::Tweener(h) => h.id(),
        }
    }
}

/// Maximale Delay-Zeit des eigenen Delay-Effekts (Ringpuffer-Groesse).
const DELAY_MAX_S: f32 = 4.0;

/// Vom Main-Thread beschrieben, vom Delay-Effekt (Audio-Thread) gelesen.
struct DelayShared {
    delay_ms: AtomicU32,
    feedback: AtomicU32,   // f32-Bits, 0..0.95
    mix: AtomicU32,        // f32-Bits, 0..1 (0 = aus)
}

/// Eigener Stereo-Delay (Ringpuffer) -- im Gegensatz zu Kiras DelayHandle ist
/// die Delay-Zeit zur Laufzeit aenderbar (delay_ms-Atomic). Neutral = mix 0.
struct DelayBuilderRT;
struct DelayEffectRT {
    shared: Arc<DelayShared>,
    bl: Vec<f32>,
    br: Vec<f32>,
    pos: usize,
    sr: u32,
}
impl EffectBuilder for DelayBuilderRT {
    type Handle = Arc<DelayShared>;
    fn build(self) -> (Box<dyn Effect>, Arc<DelayShared>) {
        let shared = Arc::new(DelayShared {
            delay_ms: AtomicU32::new(300),
            feedback: AtomicU32::new(0.5f32.to_bits()),
            mix: AtomicU32::new(0.0f32.to_bits()),
        });
        (Box::new(DelayEffectRT { shared: shared.clone(), bl: Vec::new(), br: Vec::new(), pos: 0, sr: 44100 }), shared)
    }
}
impl DelayEffectRT {
    fn alloc(&mut self, sr: u32) {
        self.sr = sr.max(1);
        let n = (DELAY_MAX_S * self.sr as f32) as usize + 1;
        self.bl = vec![0.0; n];
        self.br = vec![0.0; n];
        self.pos = 0;
    }
}
impl Effect for DelayEffectRT {
    fn init(&mut self, sample_rate: u32, _buf: usize) { self.alloc(sample_rate); }
    fn on_change_sample_rate(&mut self, sr: u32) { self.alloc(sr); }
    fn process(&mut self, input: &mut [Frame], _dt: f64, _info: &Info) {
        let n = self.bl.len();
        if n == 0 { return; }
        let mix = f32::from_bits(self.shared.mix.load(Relaxed)).clamp(0.0, 1.0);
        let fb = f32::from_bits(self.shared.feedback.load(Relaxed)).clamp(0.0, 0.95);
        let dms = self.shared.delay_ms.load(Relaxed) as u64;
        let delay = (((dms * self.sr as u64) / 1000) as usize).clamp(1, n - 1);
        for frame in input.iter_mut() {
            let read = (self.pos + n - delay) % n;
            let (wl, wr) = (self.bl[read], self.br[read]);
            self.bl[self.pos] = frame.left + wl * fb;
            self.br[self.pos] = frame.right + wr * fb;
            self.pos = (self.pos + 1) % n;
            frame.left = frame.left * (1.0 - mix) + wl * mix;
            frame.right = frame.right * (1.0 - mix) + wr * mix;
        }
    }
}

/// Haengt die Effektkette (neutral) an einen Track-Builder und liefert die
/// Steuer-Handles. Als Makro, weil Sub- und Main-TrackBuilder verschiedene
/// Typen sind (beide haben aber `add_effect`). Reihenfolge = Signalfluss:
/// EQ -> Filter -> Distortion -> Compressor -> Reverb -> Delay. Delay-Zeit fix
/// (300 ms). Default ueberall neutral (Mix 0 bzw. 0 dB / Cutoff offen).
macro_rules! attach_bus_fx {
    ($b:expr) => { BusFx {
        eq: $b.add_effect(EqFilterBuilder::new(EqFilterKind::Bell, 1000.0, Decibels(0.0), 1.0)),
        filter: $b.add_effect(FilterBuilder::new().cutoff(20000.0).resonance(0.0)),
        distortion: $b.add_effect(DistortionBuilder::new().drive(Decibels(0.0)).mix(Mix(0.0))),
        compressor: $b.add_effect(CompressorBuilder::new().mix(Mix(0.0))),
        reverb: $b.add_effect(ReverbBuilder::new().mix(Mix(0.0))),
        delay: $b.add_effect(DelayBuilderRT),
        // Panning liegt bei Kira NICHT auf dem Track selbst, sondern in einem
        // eigenen Effekt. Ohne ihn in der Kette gaebe es weder eine
        // Bus-Balance (AUDIO_BUS_PAN) noch Auto-Pan per Modulator -- und
        // Auto-Pan ist neben Tremolo die bekannteste LFO-Anwendung ueberhaupt.
        panning: $b.add_effect(PanningControlBuilder(Panning(0.0).into())),
    }};
}
use xmrs::prelude::Module;
use xmrsplayer::prelude::XmrsPlayer;

/// Woher die aktuelle Musik kommt: Stream-Datei (ogg/mp3/wav/flac) oder die
/// rohen Bytes eines Tracker-Moduls (.mod/.xm/.s3m/.it). Module werden in
/// ECHTZEIT gestreamt (eigener Kira-Sound, kein Vorab-Render): instant geladen,
/// exaktes Endlos-Loopen, wenig RAM. Bytes werden pro Play frisch geparst (ms).
enum MusicSource {
    Stream(String),
    Module(Vec<u8>),
}

/// Laufende Musik-Instanz. Stream/Static teilen die Kira-Handle-API; Module
/// laufen ueber einen Custom-Sound, gesteuert per Atomics in `ModShared`.
// Kira kennt auf wasm KEIN Streaming (`sound::streaming` ist dort
// wegkonfiguriert -- der Browser hat kein Dateisystem, von dem man nachladen
// koennte). Im Web-Build laeuft Musik deshalb ueber die STATIC-Variante:
// einmal ganz in den Speicher, dann abspielen. Fuer Modul-Musik aendert sich
// gar nichts -- die spielt ohnehin ueber unseren eigenen ModuleSound.
#[cfg(not(target_arch = "wasm32"))]
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};

enum MusicHandle {
    #[cfg(not(target_arch = "wasm32"))]
    Stream(StreamingSoundHandle<FromFileError>),
    /// Nur der Web-Build baut diese Variante: Kira kann auf wasm nicht
    /// streamen, dort wird Musik ganz geladen. Auf dem Desktop bleibt sie
    /// absichtlich ungenutzt (Streaming ist dort der bessere Weg).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Static(StaticSoundHandle),
    Module(Arc<ModShared>),
}

fn is_module_path(p: &str) -> bool {
    let l = p.to_lowercase();
    l.ends_with(".mod") || l.ends_with(".xm") || l.ends_with(".s3m") || l.ends_with(".it")
}

// ===================================================================
// Echtzeit-Modul-Streaming: Custom-Kira-Sound, der den xmrs-Player auf dem
// Audio-Thread pollt. Steuerung (Volume/Fade/Pitch/Pause/Stop/Position) ueber
// `ModShared`-Atomics. Das Modul wird beim Laden geleakt (-> 'static Borrow
// fuer den Player) und vom Sound im Drop wieder freigegeben.
// ===================================================================

/// Vom Handle (Main-Thread) beschrieben, vom Sound (Audio-Thread) gelesen.
struct ModShared {
    vol_target: AtomicU32,        // f32-Bits, linear 0..1
    fade_ms: AtomicU32,           // Ramp-Dauer beim naechsten Volume-Wechsel
    fade_curve: AtomicU8,         // FadeCurve::as_u8() -- Kurve der naechsten Ramp
    pitch: AtomicU32,             // f32-Bits, Abspielrate
    paused: AtomicBool,
    stop_now: AtomicBool,         // sofort beenden
    finish_at_zero: AtomicBool,   // nach Fade-out auf 0 beenden
    pos_frames: AtomicU64,        // Sound schreibt -> Position
    finished: AtomicBool,
    sr: AtomicU32,                // Geraete-Sample-Rate (Sound schreibt)
}
impl ModShared {
    fn new(vol: f32, pitch: f32) -> Arc<Self> {
        Arc::new(ModShared {
            vol_target: AtomicU32::new(vol.to_bits()),
            fade_ms: AtomicU32::new(5),
            fade_curve: AtomicU8::new(FadeCurve::Linear.as_u8()),
            pitch: AtomicU32::new(pitch.to_bits()),
            paused: AtomicBool::new(false),
            stop_now: AtomicBool::new(false),
            finish_at_zero: AtomicBool::new(false),
            pos_frames: AtomicU64::new(0),
            finished: AtomicBool::new(false),
            sr: AtomicU32::new(0),
        })
    }
}

/// SoundData -> via `into_sound` in einen Sound + Handle (Arc<ModShared>).
struct ModuleSoundData {
    module_ptr: *mut Module,   // geleakt; ModuleSound gibt es im Drop frei
    loop_max: usize,           // 0 = endlos
    shared: Arc<ModShared>,
}
unsafe impl Send for ModuleSoundData {}

impl SoundData for ModuleSoundData {
    type Error = ();
    type Handle = Arc<ModShared>;
    fn into_sound(self) -> Result<(Box<dyn Sound>, Self::Handle), ()> {
        let handle = self.shared.clone();
        Ok((Box::new(ModuleSound {
            player: None, module_ptr: self.module_ptr, loop_max: self.loop_max,
            shared: self.shared, created: false,
            prev: (0.0, 0.0), next: (0.0, 0.0), frac: 0.0, primed: false, ended: false,
            vol_cur: 0.0, last_target: f32::NAN, ramp_total: 1, ramp_done: 1, ramp_start: 0.0,
            ramp_start_db: db(0.0).0, ramp_tgt_db: db(0.0).0,
            ramp_curve: FadeCurve::Linear,
            pos: 0,
        }), handle))
    }
}

struct ModuleSound {
    player: Option<XmrsPlayer<'static>>,
    module_ptr: *mut Module,
    loop_max: usize,
    shared: Arc<ModShared>,
    created: bool,
    // Pitch-Resampler (fraktionale Leseposition + lineare Interpolation)
    prev: (f32, f32),
    next: (f32, f32),
    frac: f64,
    primed: bool,
    ended: bool,
    // Volume-Ramp (Fades, klickfrei)
    vol_cur: f32,
    last_target: f32,
    ramp_total: u64,
    ramp_done: u64,
    ramp_start: f32,
    // Review-Fund: `ramp_start`/`tgt` (linear 0..1) wurden bisher DIREKT linear
    // interpoliert und mit der FadeCurve geformt -- Kiras eigener Tween-Pfad
    // (AUDIO_PLAY/STOP/AUDIO_MUSIC_PLAY/STOP fade_in/out_ms, siehe `mh_set_volume`
    // + die Kira-`Tweenable for Decibels`-Impl) interpoliert stattdessen den
    // DEZIBEL-Wert linear und konvertiert erst am Ende exponentiell zu
    // Amplitude. Dezibel ist eine logarithmische Skala -- "linear in Amplitude"
    // und "linear in dB" sind fuer denselben Start/Ziel-Wert UNTERSCHIEDLICHE
    // Kurven (v.a. nahe Stille), obwohl beide dieselbe FadeCurve-Formung
    // nutzen. Diese beiden Felder cachen die dB-Werte EINMAL pro Ramp-Start
    // (nicht pro Sample -- `db()` ruft `log10()`), damit der Modul-Fade-Pfad
    // dieselbe Kurve wie der Kira-Tween-Pfad trifft.
    ramp_start_db: f32,
    ramp_tgt_db: f32,
    ramp_curve: FadeCurve,
    pos: u64,
}
// module_ptr ist exklusiv im Besitz dieses Sounds; xmrs-Daten sind Send-fähig.
unsafe impl Send for ModuleSound {}

impl ModuleSound {
    fn pull(&mut self) -> Option<(f32, f32)> {
        let p = self.player.as_mut()?;
        let l = p.next()?;
        let r = p.next()?;
        Some((l as f32 / 32768.0, r as f32 / 32768.0))
    }
}

impl Sound for ModuleSound {
    fn process(&mut self, out: &mut [Frame], dt: f64, _info: &Info) {
        if !self.created {
            let sr = (1.0 / dt).round().max(1.0) as u32;
            self.shared.sr.store(sr, Relaxed);
            let m: &'static Module = unsafe { &*self.module_ptr };
            let mut p = XmrsPlayer::new(m, sr, 0);
            p.set_max_loop_count(self.loop_max);
            self.player = Some(p);
            self.created = true;
        }
        if self.shared.stop_now.load(Relaxed) { self.ended = true; }
        let sr = self.shared.sr.load(Relaxed).max(1) as f64;
        let paused = self.shared.paused.load(Relaxed);
        let pitch = f32::from_bits(self.shared.pitch.load(Relaxed)).max(0.0) as f64;
        // Volume-Ziel/Ramp aktualisieren, wenn sich das Ziel geaendert hat.
        let tgt = f32::from_bits(self.shared.vol_target.load(Relaxed));
        if tgt.to_bits() != self.last_target.to_bits() {
            self.ramp_start = self.vol_cur;
            // dB-Endpunkte EINMAL pro Ramp-Start cachen (nicht pro Sample).
            self.ramp_start_db = db(self.ramp_start as f64).0;
            self.ramp_tgt_db = db(tgt as f64).0;
            let fade_ms = self.shared.fade_ms.load(Relaxed) as f64;
            self.ramp_total = ((fade_ms * sr / 1000.0) as u64).max(1);
            self.ramp_done = 0;
            self.last_target = tgt;
            self.ramp_curve = FadeCurve::from_u8(self.shared.fade_curve.load(Relaxed));
        }
        let finish_at_zero = self.shared.finish_at_zero.load(Relaxed);

        for frame in out.iter_mut() {
            if self.ended || paused {
                *frame = Frame::ZERO;
                continue;
            }
            if !self.primed {
                self.prev = self.pull().unwrap_or((0.0, 0.0));
                self.next = self.pull().unwrap_or((0.0, 0.0));
                self.primed = true;
            }
            let f = self.frac as f32;
            let s = (self.prev.0 + (self.next.0 - self.prev.0) * f,
                     self.prev.1 + (self.next.1 - self.prev.1) * f);
            self.frac += pitch.max(1e-6);
            while self.frac >= 1.0 {
                self.prev = self.next;
                match self.pull() {
                    Some(v) => self.next = v,
                    None => { self.ended = true; break; }
                }
                self.frac -= 1.0;
            }
            // Volume-Ramp: linear-in-dB interpolieren (wie Kiras Tweenable
            // fuer Decibels), Kurve identisch zu Kira::Easing::apply()
            // (power=2), erst am Ende exponentiell zurueck zu Amplitude.
            if self.ramp_done < self.ramp_total {
                let t = self.ramp_curve.apply(self.ramp_done as f32 / self.ramp_total as f32);
                let db_cur = self.ramp_start_db + (self.ramp_tgt_db - self.ramp_start_db) * t;
                self.vol_cur = Decibels(db_cur).as_amplitude();
                self.ramp_done += 1;
            } else {
                self.vol_cur = tgt;
                if finish_at_zero && tgt <= 0.0001 { self.ended = true; }
            }
            *frame = Frame { left: s.0 * self.vol_cur, right: s.1 * self.vol_cur };
            self.pos += 1;
        }
        self.shared.pos_frames.store(self.pos, Relaxed);
        if self.ended { self.shared.finished.store(true, Relaxed); }
    }
    fn finished(&self) -> bool { self.ended }
}

impl Drop for ModuleSound {
    fn drop(&mut self) {
        // Erst den Player fallen lassen (gibt den Borrow aufs Modul frei),
        // dann das geleakte Modul freigeben.
        self.player = None;
        if !self.module_ptr.is_null() {
            unsafe { drop(Box::from_raw(self.module_ptr)); }
            self.module_ptr = std::ptr::null_mut();
        }
    }
}

// Einheitliche Steuerung der MusicHandle-Varianten. Module-Arme schreiben die
// Atomics (Volume in Decibels -> linear via as_amplitude).
fn mh_stop(h: &mut MusicHandle, t: Tween) {
    match h {
        #[cfg(not(target_arch = "wasm32"))]
        MusicHandle::Stream(x) => x.stop(t),
        MusicHandle::Static(x) => x.stop(t),
        MusicHandle::Module(a) => a.stop_now.store(true, Relaxed),
    }
}
fn mh_pause(h: &mut MusicHandle, t: Tween) {
    match h {
        #[cfg(not(target_arch = "wasm32"))]
        MusicHandle::Stream(x) => x.pause(t),
        MusicHandle::Static(x) => x.pause(t),
        MusicHandle::Module(a) => a.paused.store(true, Relaxed),
    }
}
fn mh_resume(h: &mut MusicHandle, t: Tween) {
    match h {
        #[cfg(not(target_arch = "wasm32"))]
        MusicHandle::Stream(x) => x.resume(t),
        MusicHandle::Static(x) => x.resume(t),
        MusicHandle::Module(a) => a.paused.store(false, Relaxed),
    }
}
fn mh_set_volume(h: &mut MusicHandle, d: Decibels, t: Tween) {
    match h {
        #[cfg(not(target_arch = "wasm32"))]
        MusicHandle::Stream(x) => x.set_volume(d, t),
        MusicHandle::Static(x) => x.set_volume(d, t),
        MusicHandle::Module(a) => {
            a.fade_ms.store(5, Relaxed);
            a.fade_curve.store(FadeCurve::Linear.as_u8(), Relaxed);
            a.vol_target.store(d.as_amplitude().to_bits(), Relaxed);
        }
    }
}
fn mh_set_rate(h: &mut MusicHandle, r: f64, t: Tween) {
    match h {
        #[cfg(not(target_arch = "wasm32"))]
        MusicHandle::Stream(x) => x.set_playback_rate(r, t),
        MusicHandle::Static(x) => x.set_playback_rate(r, t),
        MusicHandle::Module(a) => a.pitch.store((r as f32).to_bits(), Relaxed),
    }
}
/// Eine Klangdatei komplett in den Speicher laden.
///
/// Statt `StaticSoundData::from_file`: das gibt es auf wasm nicht (Kira setzt
/// dort kein Dateisystem voraus). Die Bytes selbst zu lesen und als Cursor zu
/// uebergeben funktioniert auf BEIDEN Zielen gleich -- emscripten hat ein
/// virtuelles Dateisystem, aus dem `std::fs::read` liest.
fn static_von_pfad(pfad: &str) -> Result<StaticSoundData, String> {
    let bytes = crate::builtins::datei_lesen(pfad, "LOADSOUND")?;
    StaticSoundData::from_cursor(std::io::Cursor::new(bytes))
        .map_err(|e| format!("{}: {}", pfad, kira_text(&e)))
}

/// Ein Fehler der Ton-Bibliothek (Kira, Symphonia) auf Deutsch. Bis 2026.53
/// stand er roh als Debug-Text in der Meldung ("LOADSOUND: NoDefaultTrack",
/// "SoundLimitReached"); was hier nicht erkannt wird, bleibt lesbar dahinter.
pub(crate) fn kira_text(e: &dyn std::fmt::Debug) -> String {
    let roh = format!("{:?}", e);
    let was = if roh.contains("SoundLimitReached") || roh.contains("ResourceLimitReached")
        || roh.contains("CommandQueueFull") || roh.contains("Limit") {
        "zu viele gleichzeitige Klaenge oder Objekte (Grenze erreicht)"
    } else if roh.contains("UnsupportedChannelConfiguration") {
        "diese Kanalanordnung wird nicht unterstuetzt"
    } else if roh.contains("NoDefaultTrack") || roh.contains("UnknownSampleRate")
        || roh.contains("Unsupported") || roh.contains("SymphoniaError") || roh.contains("Decode") {
        "das Format wird nicht unterstuetzt oder die Datei ist beschaedigt"
    } else if roh.contains("IoError") || roh.starts_with("Io(") {
        "die Datei liess sich nicht lesen"
    } else {
        return format!("die Ton-Bibliothek meldet: {}", roh);
    };
    was.to_string()
}

/// Eine Musikdatei zum Streamen oeffnen. FLAC geht ueber den eigenen Dekoder
/// (`flac_strom.rs`): mit Kiras eigenem sprang eine FLAC-Musik nicht an den
/// Anfang zurueck, und mit Schleife -- der Vorgabe -- blieb sie stumm.
#[cfg(not(target_arch = "wasm32"))]
fn musik_strom(pfad: &str) -> Result<StreamingSoundData<kira::sound::FromFileError>, kira::sound::FromFileError> {
    if crate::flac_strom::ist_flac(pfad) {
        Ok(StreamingSoundData::from_decoder(crate::flac_strom::FlacStrom::neu(pfad)?))
    } else {
        StreamingSoundData::from_file(pfad)
    }
}

fn mh_state(h: &MusicHandle) -> PlaybackState {
    match h {
        #[cfg(not(target_arch = "wasm32"))]
        MusicHandle::Stream(x) => x.state(),
        MusicHandle::Static(x) => x.state(),
        MusicHandle::Module(a) => if a.finished.load(Relaxed) {
            PlaybackState::Stopped
        } else {
            PlaybackState::Playing
        },
    }
}

const TWO_PI: f32 = std::f32::consts::TAU;
const PI64: f64 = std::f64::consts::PI;
const RING: usize = 4096;     // Ringpuffer fuer Mono-Samples (vom Audio-Thread)
pub(crate) const FFT_N: usize = 1024;    // FFT-Fenster

// --- FFT-Tap -----------------------------------------------------------
// Statt raylibs AttachAudioMixedProcessor haengen wir einen Effect an den
// Main-Track. Sein `process` laeuft auf dem Audio-Thread und schiebt das
// gemischte Signal (mono) in einen globalen Ringpuffer; fft_bands liest ihn.
struct Ring { buf: [f32; RING], pos: usize }
static SAMPLES: Mutex<Ring> = Mutex::new(Ring { buf: [0.0; RING], pos: 0 });

// --- Mitschnitt des Mixers (AUDIO_RECORD_*) -------------------------------
// Derselbe Abgriff wie die FFT, hinter allen Bus- und Master-Effekten: was
// aufgezeichnet wird, ist genau das, was man hoert (vor der Master-
// Lautstaerke). Gebraucht vom Sequencer der Musik-Runde (2026-10-11): ein
// AUDIO_SOUND_MIX-Export ist immer trocken, Hall/Echo/Filter wirken nur live.
struct Aufnahme { frames: Vec<Frame>, max: usize }
static AUFNAHME: Mutex<Option<Aufnahme>> = Mutex::new(None);
static TAP_RATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(44100);
/// Die Master-Lautstaerke (f32-Bits). Kira wendet sie NACH den Effekten an,
/// also hinter diesem Abgriff -- Mitschnitt und Pegel rechnen sie selbst ein,
/// sonst hoerten sie etwas anderes als der Lautsprecher.
static MASTER_GAIN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);
/// Hoechster Ausschlag seit dem letzten AUDIO_PEAK (f32-Bits).
static PEAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

struct FftTapBuilder;
struct FftTapEffect;
impl EffectBuilder for FftTapBuilder {
    type Handle = ();
    fn build(self) -> (Box<dyn Effect>, ()) { (Box::new(FftTapEffect), ()) }
}
impl Effect for FftTapEffect {
    fn init(&mut self, sample_rate: u32, _internal_buffer_size: usize) {
        TAP_RATE.store(sample_rate, Relaxed);
    }
    fn on_change_sample_rate(&mut self, sample_rate: u32) {
        TAP_RATE.store(sample_rate, Relaxed);
    }
    fn process(&mut self, input: &mut [Frame], _dt: f64, _info: &Info) {
        // Kurz gesperrt: die Hauptseite haelt die Sperre nur zum Anlegen und
        // Abholen -- ein verpasster Block waere ein Knacks in der Aufnahme.
        let g = f32::from_bits(MASTER_GAIN.load(Relaxed));
        let spitze = input.iter().fold(0.0f32, |m, f| m.max(f.left.abs()).max(f.right.abs())) * g;
        let _ = PEAK.try_update(Relaxed, Relaxed, |alt| {
            if spitze > f32::from_bits(alt) { Some(spitze.to_bits()) } else { None }
        });
        if let Ok(mut a) = AUFNAHME.lock() {
            if let Some(a) = a.as_mut() {
                let rest = a.max.saturating_sub(a.frames.len());
                a.frames.extend(input[..input.len().min(rest)].iter()
                    .map(|f| Frame { left: f.left * g, right: f.right * g }));
            }
        }
        if let Ok(mut ring) = SAMPLES.try_lock() {
            let mut p = ring.pos;
            for f in input.iter() {
                ring.buf[p] = (f.left + f.right) * 0.5;
                p = (p + 1) % RING;
            }
            ring.pos = p;
        }
    }
}

/// Iterative Radix-2-FFT (in-place), N muss Zweierpotenz sein. (Verbatim aus
/// audio.rs -- gleiche Mathematik.)
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j ^= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let ang = -TWO_PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        let mut i = 0;
        while i < n {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let a = i + k;
                let b = i + k + len / 2;
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr; im[b] = im[a] - ti;
                re[a] += tr; im[a] += ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr; cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }
}

/// FFT_N Abtastwerte (die juengsten, aelteste zuerst) -> `out.len()`
/// logarithmisch verteilte Band-Pegel 0..1, mit Nachleuchten (`baender`)
/// und selbst nachgefuehrter Verstaerkung (`agc`). Eine Rechnung fuer
/// AUDIO_FFT (der Mischer) und MIC_FFT (das Mikrofon).
///
/// `dt` ist die Zeit seit dem letzten Aufruf (`vergangen`): Nachleuchten
/// und Verstaerkung klingen nach der Uhr ab, wie bisher bei 60 Aufrufen
/// je Sekunde. Bis 2026.52 klangen sie je AUFRUF ab -- auf einem 144-Hz-
/// Schirm fiel ein Spektrum gut doppelt so schnell, und wer zweimal je
/// Bild fragte, sah es halb so lange (Buch "Kleine Wunder", Kapitel 19:
/// alle 4 ms gefragt 0.03, alle 16 ms 0.33, 50 ms nach dem Ton).
pub(crate) fn baender_rechnen(proben: &[f32], baender: &mut Vec<f32>, agc: &mut f32, dt: f32,
                              out: &mut [f32]) {
    let schritte = (dt * 60.0).clamp(0.0, 60.0);
    let b = out.len();
    if b == 0 || proben.len() < FFT_N { return; }
    if baender.len() != b { *baender = vec![0.0; b]; }
    let mut re = [0.0f32; FFT_N];
    let mut im = [0.0f32; FFT_N];
    for i in 0..FFT_N {
        let w = 0.5 - 0.5 * (TWO_PI * i as f32 / (FFT_N as f32 - 1.0)).cos();
        re[i] = proben[proben.len() - FFT_N + i] * w;
    }
    fft(&mut re, &mut im);
    let half = FFT_N / 2;
    let maxbin = half as f32;
    let mut framemax = 0.0f32;
    let mut raw = vec![0.0f32; b];
    for j in 0..b {
        let lo = (maxbin.powf(j as f32 / b as f32)) as usize;
        let hi = (maxbin.powf((j + 1) as f32 / b as f32)) as usize;
        let lo = lo.max(1);
        let hi = hi.max(lo + 1).min(half);
        let mut sum = 0.0f32;
        for k in lo..hi { sum += (re[k] * re[k] + im[k] * im[k]).sqrt(); }
        raw[j] = sum / (hi - lo) as f32;
        if raw[j] > framemax { framemax = raw[j]; }
    }
    *agc = (*agc * 0.995f32.powf(schritte)).max(framemax).max(1e-4);
    let fall = 0.80f32.powf(schritte);
    for j in 0..b {
        let norm = (raw[j] / *agc).clamp(0.0, 1.0).sqrt();
        baender[j] = norm.max(baender[j] * fall);
        out[j] = baender[j];
    }
}

/// Sekunden seit dem letzten Aufruf mit derselben Uhr (`zuletzt`), und die
/// Uhr weiterstellen. Der erste Aufruf zaehlt als ein Bild (1/60 s).
pub(crate) fn vergangen(zuletzt: &mut Option<std::time::Instant>) -> f32 {
    let jetzt = std::time::Instant::now();
    let dt = zuletzt.map(|t| jetzt.duration_since(t).as_secs_f32()).unwrap_or(1.0 / 60.0);
    *zuletzt = Some(jetzt);
    dt
}

// --- Hilfs-Konvertierungen ---------------------------------------------

/// Die Regel fuer Lautstaerken (docs/module-audio.md): 0..1, mehr ist ein
/// Fehler. Bis 2026.53 wurde mehr als 1 an sieben Stellen still zu 1
/// (AUDIO_BUS_VOLUME("sfx", 2.0) -> 1.0), waehrend AUDIO_SOUND_MIX bis 4 nahm
/// -- das Mischen in einen Klang bleibt die eine Ausnahme (Verstaerkung).
pub(crate) fn lautstaerke(v: f64, fn_: &str) -> Result<f64, String> {
    if v.is_finite() && (0.0..=1.0).contains(&v) { Ok(v) }
    else { Err(format!("{}: die Lautstaerke ist 0..1, erhalten {}", fn_, v)) }
}

/// Lineare Lautstaerke 0..1 -> Kira-Dezibel. 0 -> Stille.
fn db(v: f64) -> Decibels {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0 { Decibels::SILENCE } else { Decibels((20.0 * v.log10()) as f32) }
}

/// Pan-Position 0=links .. 0.5=Mitte .. 1=rechts -> Kira-Panning(-1..1).
fn pan_of(pos: f64) -> Panning { Panning((2.0 * pos.clamp(0.0, 1.0) - 1.0) as f32) }

fn tween_now() -> Tween { Tween { duration: Duration::from_millis(4), ..Default::default() } }

/// NaN/Inf abfangen, bevor sie in den Audio-Thread gelangen: dort erzeugen sie
/// stille oder kratzende Ausgabe, die sich kaum zurueckverfolgen laesst.
fn finite(v: f64, fallback: f64) -> f64 { if v.is_finite() { v } else { fallback } }

// --- Listener/Emitter (raeumliches Audio) -------------------------------

/// DH-Weltkoordinaten (f64, beliebige Einheit) -> Kiras `mint::Vector3<f32>`.
fn vec3(x: f64, y: f64, z: f64) -> mint::Vector3<f32> {
    mint::Vector3 { x: x as f32, y: y as f32, z: z as f32 }
}

/// Blickrichtung als reine Y-Achsen-Drehung (Grad) -> Quaternion. Deckt die
/// typische Top-Down-/3rd-Person-Kamera ab (links/rechts drehen), ohne BASIC-
/// Nutzern volle Quaternionen zuzumuten (Pitch/Roll gibt's dafuer nicht).
/// Kira-Konvention: unrotiert blickt der Listener Richtung -Z, +X ist rechts.
fn yaw_quat(deg: f64) -> mint::Quaternion<f32> {
    let half = (deg.to_radians() * 0.5) as f32;
    mint::Quaternion { v: mint::Vector3 { x: 0.0, y: half.sin(), z: 0.0 }, s: half.cos() }
}

/// Zeitkurve fuer Fades/Slides -- macht sie natuerlicher als eine reine
/// lineare Rampe klingen (ein Fade-out z.B. wirkt mit "out" laenger hoerbar).
/// BASIC-seitig als Name (`"linear"`/`"in"`/`"out"`/`"inout"`), quadratische
/// Kurven (Kira: `Easing::{In,Out,InOut}Powi(2)`). Fuer den Kira-Tween-Pfad
/// direkt nach `Easing` konvertierbar; fuer den Modul-Fade (eigener Ramp,
/// kein Kira-Tween) liefert `apply()` dieselbe Mathematik als reine Funktion.
#[derive(Clone, Copy, PartialEq)]
enum FadeCurve { Linear, In, Out, InOut }

impl FadeCurve {
    fn parse(name: &str, fn_: &str) -> Result<Self, String> {
        Ok(match crate::argument::ton_kurve(fn_, name)? {
            "in_quad" => Self::In,
            "out_quad" => Self::Out,
            "inout_quad" => Self::InOut,
            _ => Self::Linear,
        })
    }
    fn to_kira(self) -> Easing {
        match self {
            Self::Linear => Easing::Linear,
            Self::In => Easing::InPowi(2),
            Self::Out => Easing::OutPowi(2),
            Self::InOut => Easing::InOutPowi(2),
        }
    }
    /// Normalisierte Zeit `t` (0..1) -> geformte Zeit (0..1). Fuer den
    /// Modul-Fade-Ramp (audio-Thread-Hot-Path, kein Kira-Tween beteiligt).
    /// Identische Mathematik zu Kira's `Easing::apply()` mit power=2.
    fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::In => t * t,
            Self::Out => 1.0 - (1.0 - t) * (1.0 - t),
            Self::InOut => if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t) * (1.0 - t) },
        }
    }
    fn as_u8(self) -> u8 {
        match self { Self::Linear => 0, Self::In => 1, Self::Out => 2, Self::InOut => 3 }
    }
    fn from_u8(v: u8) -> Self {
        match v { 1 => Self::In, 2 => Self::Out, 3 => Self::InOut, _ => Self::Linear }
    }
}

fn tween_ms_eased(ms: i64, curve: FadeCurve) -> Tween {
    Tween { duration: Duration::from_millis(ms.max(0) as u64), easing: curve.to_kira(), ..Default::default() }
}

// --- Per-Sound-Slot (SFX/Tone/Sample) ----------------------------------

/// Ein "Channel" == ein geladener/gebauter Sound. `data` ist die (billig
/// klonbare) Sample-Quelle, `handle` die zuletzt gestartete Instanz.
/// `data == None` markiert einen via UNLOADSOUND freigegebenen Slot
/// (Frame-Puffer freigegeben, Index bleibt als Tombstone stabil).
struct SoundSlot {
    data: Option<StaticSoundData>,
    handle: Option<StaticSoundHandle>,
    /// Weitere Instanzen aus AUDIO_PLAY_AT, die noch warten oder klingen.
    /// Bis 2026.28 stoppte jedes AUDIO_PLAY_AT die vorige Instanz desselben
    /// Klangs -- ein Sequencer, der dieselbe Hi-Hat zwei Schritte voraus
    /// plant, loeschte damit die erste, bevor sie erklang (gemessen am
    /// Mischer: von zwei geplanten Einsaetzen kam einer an; Musik-Runde).
    /// STOP/PAUSE/RESUME/Lautstaerke/Tonhoehe/Pan wirken auf alle.
    geplant: Vec<(StaticSoundHandle, Option<(i64, u64)>)>,
    /// Uhr und Tick, auf die `handle` wartet (AUDIO_PLAY_AT), sonst None.
    /// Kira meldet einen wartenden Klang schon als `Playing` -- AUDIO_IS_PLAYING
    /// fragt darum selbst, ob die Uhr den Tick erreicht hat.
    start: Option<(i64, u64)>,
    vol: f32,                 // getrackte Lautstaerke (linear 0..1)
    loops: i64,               // verbleibende endliche Wiederholungen (>0); -1 endlos via loop_region; 0 keine
    pan_anim: Option<Pendulum>, // AUTOPAN (per-Frame); SLIDE laeuft als Kira-Tween
    /// Wo die zuletzt gestartete Instanz steht -- gespiegelt, weil Kira das
    /// Pan nur setzen, nicht lesen kann (AUDIO_GET_PAN). Eine neue Instanz
    /// beginnt in der Mitte; AUTOPAN steht in pan_anim und gewinnt.
    pan: PanLage,
    /// Dieselbe Welle ohne die 5-ms-Blenden -- nur bei AUDIO_TONE und
    /// AUDIO_NOISE. Endlos gespielt (loops = -1) laeuft diese: Die Blenden
    /// sind fuer einen einzelnen Ton da, in einer Schleife waeren sie an
    /// jeder Naht eine Luecke (Buch "Kleine Wunder", Kapitel 18: der
    /// Theremin flatterte viermal je Sekunde, gemessen -6 dB fuer zwei
    /// Halbwellen).
    schleife: Option<StaticSoundData>,
    /// Wer ihn freigegeben hat, wenn nicht SOUND_FREE selbst: SAMPLE_FREE
    /// nimmt die Klaenge seiner Tonhoehen mit (Bericht 3, D8).
    frei_von: Option<&'static str>,
}

impl SoundSlot {
    /// Das Handle und alle geplanten Instanzen.
    fn alle(&mut self) -> impl Iterator<Item = &mut StaticSoundHandle> {
        self.handle.iter_mut().chain(self.geplant.iter_mut().map(|(h, _)| h))
    }
    fn weitere_stoppen(&mut self) {
        for (h, _) in &mut self.geplant { h.stop(tween_now()); }
        self.geplant.clear();
    }
    /// Jede Instanz mit ihrem Start-Tick.
    fn instanzen(&self) -> impl Iterator<Item = (&StaticSoundHandle, &Option<(i64, u64)>)> {
        self.handle.iter().map(move |h| (h, &self.start)).chain(self.geplant.iter().map(|(h, st)| (h, st)))
    }
}

/// Ein geladenes PCM-Sample fuer den Amiga-Stil-Sampler (SAMPLE_*).
struct Sample {
    data: Vec<f32>,
    sr: u32,
    loop_start: usize,
    loop_end: usize,
    /// Wie die Loop-Region laeuft (nur wenn `loop_end > loop_start`).
    loop_mode: LoopArt,
}

/// Loop-Art eines Samples: vorwaerts springt am Ende auf den Anfang der
/// Region, pingpong laeuft sie rueckwaerts wieder hinunter (Dreieck) --
/// die zwei Arten, die das Tracker-Format der Qt-Fassung kennt.
#[derive(Clone, Copy, PartialEq, Debug)]
enum LoopArt { Vorwaerts, Pingpong }

impl LoopArt {
    fn parse(s: &str, befehl: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "vorwaerts" | "forward" => Ok(LoopArt::Vorwaerts),
            "pingpong" => Ok(LoopArt::Pingpong),
            _ => Err(format!("{}: unbekannte Loop-Art '{}' (erlaubt: vorwaerts/forward, pingpong)", befehl, s)),
        }
    }
}

/// AUTOPAN-Pendel (per-Frame in update() geschrieben).
#[derive(Clone, Copy)]
struct Pendulum { period_s: f64, depth: f64, start: std::time::Instant }

/// Eine Kira-Uhr + der zuletzt KOMMANDIERTE Ticking-Zustand. `ClockHandle::
/// ticking()` spiegelt Kiras Audio-Thread nur asynchron (per Kommando-Queue,
/// erst beim naechsten Audio-Callback aktualisiert) -- eine Abfrage direkt
/// nach START/PAUSE/STOP koennte sonst kurzzeitig den alten Wert zeigen.
/// Da Drachenhauch der einzige Aufrufer ist, ist der selbst mitgefuehrte Wert
/// immer sofort korrekt (kein Audio-Thread-Race).
struct ClockSlot { handle: ClockHandle, ticking: bool }

/// Die Lage eines Klangs ohne AUTOPAN, 0 = links .. 1 = rechts wie pan_of.
/// Gleiten ist eine Wanderung (AUDIO_PAN_SLIDE), die Kira als Tween fuehrt;
/// wo sie gerade ist, rechnet jetzt() mit derselben Kurve nach.
#[derive(Clone, Copy)]
enum PanLage {
    Fest(f64),
    Gleiten { von: f64, nach: f64, start: std::time::Instant, ms: i64, kurve: FadeCurve },
}

impl PanLage {
    const MITTE: PanLage = PanLage::Fest(0.5);

    fn jetzt(&self) -> f64 {
        match *self {
            PanLage::Fest(p) => p,
            PanLage::Gleiten { von, nach, start, ms, kurve } => {
                let t = start.elapsed().as_secs_f64() * 1000.0 / ms.max(1) as f64;
                von + (nach - von) * kurve.apply(t as f32) as f64
            }
        }
    }

    /// Setzt die Lage an einer neuen Instanz (eine Wanderung laeuft fuer den
    /// Rest ihrer Zeit weiter).
    fn anwenden(&self, h: &mut StaticSoundHandle) {
        h.set_panning(pan_of(self.jetzt()), tween_now());
        if let PanLage::Gleiten { nach, start, ms, kurve, .. } = *self {
            let rest = ms - start.elapsed().as_millis() as i64;
            if rest > 0 { h.set_panning(pan_of(nach), tween_ms_eased(rest, kurve)); }
        }
    }
}

/// Pendel-Position 0..1 (pure, fuer #[test]). Kosinus-foermig, startet links.
fn pendulum_pos(elapsed_s: f64, period_s: f64, depth: f64) -> f64 {
    let d = depth.clamp(0.0, 1.0);
    0.5 - 0.5 * d * (std::f64::consts::TAU * elapsed_s / period_s).cos()
}

// --- Musik (Stream) ----------------------------------------------------

/// Die EINSTELLUNGEN eines Busses -- gespiegelt, weil Kira-Handles nur
/// gesetzt, nicht gelesen werden koennen. Grundlage fuer `AUDIO_PUSH`/
/// `AUDIO_POP`: ohne diese Kopie waere gar nicht bekannt, wohin
/// zurueckgestellt werden soll.
///
/// Die Vorgabe ist der NEUTRALE Zustand -- so, wie ein Bus ohne jeden
/// Effekt-Aufruf klingt.
#[derive(Clone, Copy)]
struct BusValues {
    volume: f64,
    pan: f64,
    filter_cutoff: f64,
    filter_res: f64,
    reverb_mix: f64,
    reverb_fb: f64,
    reverb_damp: f64,
    delay_mix: f64,
    delay_fb: f64,
    delay_time: i64,
    dist_amount: f64,
    dist_mix: f64,
    comp_thresh: f64,
    comp_ratio: f64,
    comp_makeup: f64,
    eq_freq: f64,
    eq_gain: f64,
    eq_q: f64,
}

impl Default for BusValues {
    fn default() -> Self {
        BusValues {
            volume: 1.0, pan: 0.0,
            filter_cutoff: 20000.0, filter_res: 0.0,
            reverb_mix: 0.0, reverb_fb: 0.9, reverb_damp: 0.1,
            delay_mix: 0.0, delay_fb: 0.5, delay_time: 300,
            dist_amount: 0.0, dist_mix: 1.0,
            comp_thresh: 0.0, comp_ratio: 1.0, comp_makeup: 0.0,
            eq_freq: 1000.0, eq_gain: 0.0, eq_q: 1.0,
        }
    }
}

// --- Welcher Kira-Backend? -------------------------------------------------
// Im Browser gibt es kein Audio-Geraet: cpal hat keinen emscripten-Host mehr,
// und sein WebAudio-Host haengt an wasm-bindgen-JS-Glue, das emscripten nicht
// liefert. Frueher starb dort JEDES Programm, das Ton anfasst
// ("NoDefaultOutputDevice") -- und damit auch jede Demo, die ihren Ablaufplan
// an AUDIO_MUSIC_POSITION haengt.
//
// Emscripten bringt aber eine eigene OpenAL-Umsetzung mit, die auf WebAudio
// zeichnet. `web_audio::WebBackend` nimmt Kiras fertigen Mix und schiebt ihn
// dort hinein -- Ton im Browser ist damit HOERBAR, und die Warteschlange taktet
// sich von selbst in Echtzeit (siehe web_audio.rs).
#[cfg(target_os = "emscripten")]
type Backend = crate::web_audio::WebBackend;
// Auf dem Desktop das Geraet -- oder stumm, wenn DHRT_OHNE_AUDIO gesetzt ist
// (audio_backend.rs).
#[cfg(not(target_os = "emscripten"))]
type Backend = crate::audio_backend::WahlBackend;

/// Abtastrate im Browser.
#[cfg(target_os = "emscripten")]
const WEB_SR: u32 = 44100;

pub struct Audio {
    manager: AudioManager<Backend>,
    // Mixer-Busse: SFX/Sampler/Tone laufen auf sfx_track, Musik auf
    // music_track (beide routen in den Main-Track, wo der FFT-Tap haengt).
    // Bus-Volume × Sound-Volume multiplizieren sich im Mixer -> echter Master.
    sfx_track: TrackHandle,
    music_track: TrackHandle,
    /// Bus `speech` (SPEAK, sprache.rs): eigene Lautstaerke, keine Effektkette.
    speech_track: TrackHandle,
    speech_handles: Vec<StaticSoundHandle>,
    sfx_bus: f32,
    music_bus: f32,
    master_bus: f32,
    speech_bus: f32,
    // Echtzeit-Effektketten je Bus (Filter/Reverb/Delay).
    sfx_fx: BusFx,
    music_fx: BusFx,
    master_fx: BusFx,
    /// Gespiegelte Bus-Einstellungen (sfx/music/master) + Stapel fuer
    /// AUDIO_PUSH/AUDIO_POP.
    bus_values: [BusValues; 3],
    audio_stack: Vec<([BusValues; 3], f32)>,
    sounds: Vec<SoundSlot>,
    samples: Vec<Sample>,
    /// SAMPLE_FREE: der Platz bleibt gesperrt stehen, die Daten sind weg.
    sample_frei: Vec<bool>,
    sample_cache: HashMap<(usize, i64, i64), i64>,
    /// LOADSOUND-Cache wie bei LOADIMAGE: Pfad (roh und absolut) und Alias
    /// aus LOAD_ASSETS -> Klang, dazu Groesse und Aenderungszeit der Datei.
    /// Bis 2026.54 versprach die Doku ihn, die Laufzeit lud jedes Mal neu
    /// (Bericht 2, A7).
    klang_cache: HashMap<String, i64>,
    klang_stand: HashMap<i64, (u64, Option<std::time::SystemTime>)>,
    // Kira-Uhren fuer sample-genaues Musik-/Rhythmus-Timing (AUDIO_CLOCK_*).
    // `None` = per AUDIO_CLOCK_REMOVE entfernt (Tombstone, Index bleibt stabil;
    // Kira kennt kein remove_clock() -- nur Handle-Drop gibt die Uhr frei).
    clocks: Vec<Option<ClockSlot>>,
    // Raeumliches Audio: Listener (Ohr/Kamera-Position) + Emitter (spatiale
    // Sub-Tracks, an je einen Listener gebunden -- Kira berechnet Panning/
    // Lautstaerke-Abnahme daraus selbst). Gleiches Tombstone-Vec-Pattern wie
    // Clocks (kein remove_listener()/remove_spatial_sub_track() -- nur Drop).
    listeners: Vec<Option<ListenerHandle>>,
    emitters: Vec<Option<SpatialTrackHandle>>,
    /// Zu jedem Emitter sein Listener (AUDIO_LISTENER_FREE nimmt sie mit).
    emitter_hoerer: Vec<i64>,
    /// Je Emitter: hat AUDIO_LISTENER_FREE ihn mitgenommen? Dann nennt der
    /// Grabstein den Hoerer (Bericht 3, D8).
    emitter_mit_hoerer: Vec<bool>,
    // Modulatoren (AUDIO_LFO_* / AUDIO_TWEENER_*): Kira faehrt sie auf dem
    // Audio-Thread und speist damit Parameter -- das DH-Programm muss pro Frame
    // NICHTS nachrechnen. Gleiches Tombstone-Vec-Pattern wie Clocks (Kira kennt
    // kein remove_modulator(), nur Handle-Drop gibt sie frei).
    mods: Vec<Option<ModSlot>>,
    /// Welcher Modulator welchen Bus-Parameter faehrt (Modulator, Bus, Ziel).
    /// AUDIO_MOD_REMOVE schreibt danach den festen Wert aus `bus_values`
    /// zurueck -- sonst bliebe der Parameter auf dem zufaelligen letzten
    /// Wert stehen, und AUDIO_BUS_GET_VOLUME meldete etwas anderes, als man
    /// hoert (Buch "Kleine Wunder", Kapitel 18: Tremolo aus, der Bus blieb
    /// bei 94 %, die Abfrage sagte 1.0).
    mod_bindungen: Vec<(usize, String, String)>,
    num_channels: i64,
    bands: Vec<f32>,
    agc: f32,
    /// Wann AUDIO_FFT zuletzt gefragt wurde (`vergangen`).
    fft_zuletzt: Option<std::time::Instant>,
    lofi: bool,
    lofi_bits: u32,
    lofi_cutoff: f64,
    // Musik (genau eine gleichzeitig)
    music_source: Option<MusicSource>,
    music_handle: Option<MusicHandle>,
    music_vol: f32,
    music_pitch: f32,
    music_loops: i64,         // verbleibende Wiederholungen; -1 endlos
    music_queue: Option<String>,
    music_paused: bool,
    /// Laeuft der Ton stumm (DHRT_OHNE_AUDIO, audio_backend.rs)?
    pub stumm: bool,
}

impl Audio {
    pub fn new() -> Result<Audio, String> {
        // Master-Track: erst die Effektkette, dann der FFT-Tap zuletzt ->
        // die FFT erfasst den fertig prozessierten Mix.
        let mut main = MainTrackBuilder::new();
        let master_fx = attach_bus_fx!(main);
        main.add_effect(FftTapBuilder);
        #[allow(unused_mut)]
        let mut settings = AudioManagerSettings::<Backend> {
            main_track_builder: main, ..Default::default() };
        #[cfg(target_os = "emscripten")]
        { settings.backend_settings = WEB_SR; }
        #[cfg(not(target_os = "emscripten"))]
        { settings.backend_settings = crate::audio_backend::stumm_gewuenscht(); }
        let mut manager = AudioManager::<Backend>::new(settings)
            .map_err(|e| format!("Audio-Geraet konnte nicht initialisiert werden: {e:?}"))?;
        // Welches Backend wirklich laeuft (fuer AUDIO_IS_SILENT).
        #[cfg(not(target_os = "emscripten"))]
        let stumm = matches!(manager.backend_mut(), crate::audio_backend::WahlBackend::Stumm { .. });
        let mut sfx_b = TrackBuilder::new();
        let sfx_fx = attach_bus_fx!(sfx_b);
        let sfx_track = manager.add_sub_track(sfx_b)
            .map_err(|e| format!("SFX-Bus konnte nicht angelegt werden: {e:?}"))?;
        let mut music_b = TrackBuilder::new();
        let music_fx = attach_bus_fx!(music_b);
        let music_track = manager.add_sub_track(music_b)
            .map_err(|e| format!("Musik-Bus konnte nicht angelegt werden: {e:?}"))?;
        let speech_track = manager.add_sub_track(TrackBuilder::new())
            .map_err(|e| format!("Sprach-Bus konnte nicht angelegt werden: {e:?}"))?;
        Ok(Audio {
            manager, sfx_track, music_track, speech_track, speech_handles: Vec::new(),
            sfx_bus: 1.0, music_bus: 1.0, master_bus: 1.0, speech_bus: 1.0,
            sfx_fx, music_fx, master_fx,
            bus_values: [BusValues::default(); 3], audio_stack: Vec::new(),
            sounds: Vec::new(), samples: Vec::new(), sample_frei: Vec::new(),
            sample_cache: HashMap::new(), klang_cache: HashMap::new(), klang_stand: HashMap::new(), clocks: Vec::new(),
            listeners: Vec::new(), emitters: Vec::new(), emitter_hoerer: Vec::new(), emitter_mit_hoerer: Vec::new(), mods: Vec::new(), mod_bindungen: Vec::new(), num_channels: 16,
            bands: Vec::new(), agc: 1e-4, fft_zuletzt: None,
            lofi: false, lofi_bits: 8, lofi_cutoff: 3300.0,
            music_source: None, music_handle: None, music_vol: 1.0, music_pitch: 1.0,
            music_loops: -1, music_queue: None, music_paused: false,
            #[cfg(not(target_os = "emscripten"))]
            stumm,
            #[cfg(target_os = "emscripten")]
            stumm: false,
        })
    }

    // ---- intern: Sound aus Float-Buffer bauen + registrieren ----------

    fn make_data_mono(&self, buf: &[f64], vol: f64, sr: u32) -> StaticSoundData {
        self.mono_daten(buf, vol, sr, true)
    }

    /// Wie `make_data_mono`; `blenden = false` laesst die 5-ms-Flanken weg
    /// (die Fassung fuer Endlosschleifen, `SoundSlot::schleife`).
    fn mono_daten(&self, buf: &[f64], vol: f64, sr: u32, blenden: bool) -> StaticSoundData {
        let n = buf.len();
        let vol = vol.clamp(0.0, 1.0);
        let mut work;
        let src: &[f64] = if self.lofi {
            work = buf.to_vec();
            lofi_chain(&mut work, sr, self.lofi_bits, self.lofi_cutoff);
            &work
        } else { buf };
        let fade = if blenden { ((sr as f64 * 0.005) as usize).min(n / 4) } else { 0 };
        let frames: Arc<[Frame]> = (0..n).map(|i| {
            let mut e = 1.0;
            if fade > 0 {
                if i < fade { e = i as f64 / fade as f64; }
                else if i >= n - fade { e = (n - 1 - i) as f64 / fade as f64; }
            }
            let s = (src[i] * e * vol).clamp(-1.0, 1.0) as f32;
            Frame { left: s, right: s }
        }).collect();
        StaticSoundData { sample_rate: sr, frames, settings: StaticSoundSettings::new(), slice: None }
    }

    fn make_data_stereo(&self, left: &[f64], right: &[f64], vol: f64, sr: u32) -> StaticSoundData {
        let n = left.len();
        let vol = vol.clamp(0.0, 1.0);
        let (mut wl, mut wr);
        let (l, r): (&[f64], &[f64]) = if self.lofi {
            wl = left.to_vec(); wr = right.to_vec();
            lofi_chain(&mut wl, sr, self.lofi_bits, self.lofi_cutoff);
            lofi_chain(&mut wr, sr, self.lofi_bits, self.lofi_cutoff);
            (&wl, &wr)
        } else { (left, right) };
        let fade = ((sr as f64 * 0.005) as usize).min(n / 4);
        let frames: Arc<[Frame]> = (0..n).map(|i| {
            let mut e = 1.0;
            if fade > 0 {
                if i < fade { e = i as f64 / fade as f64; }
                else if i >= n - fade { e = (n - 1 - i) as f64 / fade as f64; }
            }
            Frame {
                left: (l[i] * e * vol).clamp(-1.0, 1.0) as f32,
                right: (r[i] * e * vol).clamp(-1.0, 1.0) as f32,
            }
        }).collect();
        StaticSoundData { sample_rate: sr, frames, settings: StaticSoundSettings::new(), slice: None }
    }

    fn push_slot(&mut self, data: StaticSoundData, vol: f32) -> i64 {
        self.sounds.push(SoundSlot { data: Some(data), handle: None, geplant: Vec::new(), start: None, vol, loops: 0, pan_anim: None, pan: PanLage::MITTE, schleife: None, frei_von: None });
        (self.sounds.len() - 1) as i64
    }

    // --- Sprachausgabe (sprache.rs) ----------------------------------------
    /// Klang aus rohen Mono-Abtastwerten: derselbe Weg wie AUDIO_NOTE, samt
    /// Lo-Fi und den 5-ms-Flanken gegen Knackser.
    pub fn sound_aus_pcm(&mut self, samples: &[f64], sr: u32) -> i64 {
        let data = self.make_data_mono(samples, 1.0, sr);
        self.push_slot(data, 1.0)
    }

    /// Eine eigene Kopie des Klangs in einem neuen Slot (SPEAK_SOUND). Die
    /// Abtastwerte teilt Kira (`StaticSoundData` haelt sie in einem Arc).
    pub fn sound_kopie(&mut self, idx: i64, fn_: &str) -> Result<i64, String> {
        let data = self.slot(idx, fn_)?.data.clone()
            .ok_or_else(|| crate::handle::frei_meldung(fn_, "SOUND", idx, "SOUND_FREE"))?;
        Ok(self.push_slot(data, 1.0))
    }

    /// Lebt der Slot noch (nicht per UNLOADSOUND freigegeben)?
    pub fn sound_lebt(&self, idx: i64) -> bool {
        usize::try_from(idx).ok().and_then(|i| self.sounds.get(i)).map_or(false, |s| s.data.is_some())
    }

    pub fn sound_dauer(&self, idx: i64) -> Result<Duration, String> {
        let d = self.slot(idx, "SPEAK")?.data.as_ref()
            .ok_or_else(|| crate::handle::frei_meldung("SPEAK", "SOUND", idx, "SOUND_FREE"))?;
        Ok(Duration::from_secs_f64(d.frames.len() as f64 / d.sample_rate.max(1) as f64))
    }

    /// Eine gesprochene Zeile auf dem Bus `speech`, ab `verzoegerung` -- Kira
    /// zaehlt sie auf dem Audio-Faden herunter, so reiht sich eine Ansage
    /// hinter die vorige, ohne dass jemand je Bild nachfragen muss. Die
    /// Handles bleiben hier, damit SPEAK_STOP alles Geplante zugleich
    /// anhaelt; ein zweites SPEAK desselben Textes stoppt das erste NICHT
    /// (anders als AUDIO_PLAY auf demselben Slot).
    pub fn speech_play(&mut self, idx: i64, verzoegerung: Duration) -> Result<(), String> {
        let settings = StaticSoundSettings::new().start_time(StartTime::Delayed(verzoegerung));
        let data = self.slot(idx, "SPEAK")?.data.as_ref()
            .ok_or_else(|| crate::handle::frei_meldung("SPEAK", "SOUND", idx, "SOUND_FREE"))?
            .clone().with_settings(settings);
        let handle = self.speech_track.play(data).map_err(|e| format!("SPEAK: {}", kira_text(&e)))?;
        self.speech_handles.retain(|h| h.state() != PlaybackState::Stopped);
        self.speech_handles.push(handle);
        Ok(())
    }

    pub fn speech_stop(&mut self) {
        for h in &mut self.speech_handles { h.stop(tween_now()); }
        self.speech_handles.clear();
    }

    /// UNLOADSOUND(sound) -- stoppt die laufende Instanz und gibt den
    /// Frame-Puffer frei. Der Slot-Index bleibt als Tombstone gueltig
    /// (kein Recycling -> alte Handles aliasen nie einen neuen Sound),
    /// erneutes Abspielen wirft eine klare Meldung. SAMPLE_PLAY-Cache-
    /// Eintraege, die auf diesen Slot zeigen, werden invalidiert.
    pub fn unload_sound(&mut self, idx: i64) -> Result<(), String> {
        let s = self.slot_mut(idx, "UNLOADSOUND")?;
        if let Some(h) = s.handle.as_mut() { h.stop(tween_now()); }
        s.weitere_stoppen();
        s.handle = None;
        s.data = None;
        s.schleife = None;
        s.pan_anim = None;
        self.sample_cache.retain(|_, &mut v| v != idx);
        self.klang_cache.retain(|_, v| *v != idx);
        Ok(())
    }

    /// AUDIO_SOUND_COUNT() -- Anzahl lebender (nicht freigegebener) Sound-Slots.
    /// Diagnose gegen Puffer-Akkumulation in langen Songs.
    pub fn sound_count(&self) -> i64 {
        self.sounds.iter().filter(|s| s.data.is_some()).count() as i64
    }

    /// Der Platz eines Klangs -- auch ein freigegebener (seine `data` ist
    /// dann `None`; wer sie braucht, meldet `handle::frei_meldung`).
    fn slot(&self, idx: i64, fn_: &str) -> Result<&SoundSlot, String> {
        (idx >= 0).then(|| self.sounds.get(idx as usize)).flatten()
            .ok_or_else(|| crate::handle::ungueltig(fn_, "SOUND", idx))
    }
    fn slot_mut(&mut self, idx: i64, fn_: &str) -> Result<&mut SoundSlot, String> {
        if idx < 0 { return Err(crate::handle::ungueltig(fn_, "SOUND", idx)); }
        self.sounds.get_mut(idx as usize)
            .ok_or_else(|| crate::handle::ungueltig(fn_, "SOUND", idx))
    }
    /// Der Platz eines LEBENDEN Klangs -- fuer Setzer (Lautstaerke, Tonhoehe,
    /// Pan). Nach SOUND_FREE ist Setzen ein Fehler wie bei jedem Handle; nur
    /// Fragen und Stoppen bleiben still. Bis 2026.54 setzten AUDIO_VOLUME,
    /// AUDIO_PITCH und AUDIO_PAN still ins Leere (Bericht 3, D7).
    fn lebt_mut(&mut self, idx: i64, fn_: &str) -> Result<&mut SoundSlot, String> {
        let s = self.slot(idx, fn_)?;
        if s.data.is_none() {
            return Err(crate::handle::frei_meldung(fn_, "SOUND", idx, s.frei_von.unwrap_or("SOUND_FREE")));
        }
        self.slot_mut(idx, fn_)
    }

    /// Startet einen Slot neu (stoppt die alte Instanz) mit gegebener
    /// Lautstaerke/Loop/Fade. Gemeinsamer Kern fuer PLAYSOUND + AUDIO_PLAY.
    fn start_slot(&mut self, idx: i64, fn_: &str, vol: f64, loops: i64, fade_in_ms: i64,
                  curve: FadeCurve) -> Result<(), String> {
        let vol = lautstaerke(vol, fn_)?;
        // alte Instanz(en) stoppen -- AUDIO_PLAY spielt den Klang EINMAL
        { let s = self.slot_mut(idx, fn_)?;
          if let Some(h) = s.handle.as_mut() { h.stop(tween_now()); }
          s.weitere_stoppen();
          s.start = None; }
        let mut settings = StaticSoundSettings::new();
        if loops < 0 { settings = settings.loop_region(0.0..); }
        settings = settings.volume(if fade_in_ms > 0 { Decibels::SILENCE } else { db(vol) });
        let data = self.spieldaten(idx, fn_, loops < 0)?.with_settings(settings);
        let mut handle = self.sfx_track.play(data)   // SFX-Bus
            .map_err(|e| format!("{}: {}", fn_, kira_text(&e)))?;
        if fade_in_ms > 0 { handle.set_volume(db(vol), tween_ms_eased(fade_in_ms, curve)); }
        let s = self.slot_mut(idx, fn_)?;
        s.handle = Some(handle);
        s.vol = vol as f32;
        s.loops = if loops < 0 { -1 } else { loops };
        s.pan_anim = None;
        s.pan = PanLage::MITTE;
        Ok(())
    }

    /// AUDIO_PLAY_AT(sound, clock, ticks[, volume[, loops]]) -- wie AUDIO_PLAY,
    /// aber der Start wird an einen Clock-Tick gebunden statt sofort zu
    /// erfolgen: sample-genau, weil Kira selbst auf dem Audio-Thread
    /// vergleicht, wann die Uhr `ticks` erreicht (kein Polling/Update-Call
    /// noetig -- anders als das frame-getriebene `timer`-Modul).
    pub fn ch_play_at(&mut self, idx: i64, clock_idx: i64, ticks: i64,
                       volume: f64, loops: i64) -> Result<i64, String> {
        let clock_id = self.clock_slot(clock_idx, "AUDIO_PLAY_AT")?.handle.id();
        let vol = lautstaerke(volume, "AUDIO_PLAY_AT")?;
        // NICHT stoppen: die vorige Instanz wartet vielleicht noch auf ihren
        // Tick (Sequencer, Tracker) oder klingt aus -- sie wird eine weitere
        { let s = self.slot_mut(idx, "AUDIO_PLAY_AT")?;
          s.geplant.retain(|(h, _)| h.state() != PlaybackState::Stopped);
          let alt_start = s.start.take();
          if let Some(h) = s.handle.take() {
              if h.state() != PlaybackState::Stopped { s.geplant.push((h, alt_start)); }
          } }
        let mut settings = StaticSoundSettings::new()
            .start_time(ClockTime { clock: clock_id, ticks: ticks as u64, fraction: 0.0 })
            .volume(db(vol));
        if loops < 0 { settings = settings.loop_region(0.0..); }
        let data = self.spieldaten(idx, "AUDIO_PLAY_AT", loops < 0)?.with_settings(settings);
        let handle = self.sfx_track.play(data)
            .map_err(|e| format!("AUDIO_PLAY_AT: {}", kira_text(&e)))?;
        let s = self.slot_mut(idx, "AUDIO_PLAY_AT")?;
        s.handle = Some(handle);
        s.start = Some((clock_idx, ticks as u64));
        s.vol = vol as f32;
        s.loops = if loops < 0 { -1 } else { loops };
        s.pan_anim = None;
        s.pan = PanLage::MITTE;
        Ok(idx)
    }

    /// AUDIO_PLAY_VOICE(sound[, volume[, loops]]) -- spielt den Klang als
    /// WEITERE Stimme: eine laufende Instanz klingt weiter (AUDIO_PLAY schneidet
    /// sie ab, ein Kanal ist der Klang selbst). Fuer Schuesse, Schritte,
    /// Klavier -- derselbe Klang mehrmals uebereinander. AUDIO_STOP stoppt alle.
    pub fn ch_play_voice(&mut self, idx: i64, volume: f64, loops: i64) -> Result<i64, String> {
        let vol = lautstaerke(volume, "AUDIO_PLAY_VOICE")?;
        { let s = self.slot_mut(idx, "AUDIO_PLAY_VOICE")?;
          s.geplant.retain(|(h, _)| h.state() != PlaybackState::Stopped);
          let alt_start = s.start.take();
          if let Some(h) = s.handle.take() {
              if h.state() != PlaybackState::Stopped { s.geplant.push((h, alt_start)); }
          } }
        let mut settings = StaticSoundSettings::new().volume(db(vol));
        if loops < 0 { settings = settings.loop_region(0.0..); }
        let data = self.spieldaten(idx, "AUDIO_PLAY_VOICE", loops < 0)?.with_settings(settings);
        let handle = self.sfx_track.play(data)
            .map_err(|e| format!("AUDIO_PLAY_VOICE: {}", kira_text(&e)))?;
        let s = self.slot_mut(idx, "AUDIO_PLAY_VOICE")?;
        s.handle = Some(handle);
        s.vol = vol as f32;
        s.loops = if loops < 0 { -1 } else { loops };
        s.pan_anim = None;
        s.pan = PanLage::MITTE;
        Ok(idx)
    }

    // ================= Clock (sample-genaues Musik-/Rhythmus-Timing) ======

    fn clock_slot(&self, idx: i64, fn_: &str) -> Result<&ClockSlot, String> {
        crate::handle::griff(&self.clocks, idx, fn_, "AUDIO_CLOCK", "AUDIO_CLOCK_FREE")
    }
    fn clock_slot_mut(&mut self, idx: i64, fn_: &str) -> Result<&mut ClockSlot, String> {
        crate::handle::griff_mut(&mut self.clocks, idx, fn_, "AUDIO_CLOCK", "AUDIO_CLOCK_FREE")
    }

    /// AUDIO_CLOCK_NEW(ticks_per_second) -- neue Uhr, startet PAUSIERT (Kira-
    /// Konvention -- explizit AUDIO_CLOCK_START noetig). `ticks_per_second`
    /// ist die einzige Geschwindigkeits-Einheit; BPM rechnet der Aufrufer
    /// selbst um (z.B. `bpm / 60.0 * subdivisions`).
    // --- Modulatoren: LFO + Tweener -------------------------------------
    // Der Gewinn liegt darin, dass Kira sie auf dem AUDIO-Thread faehrt: ein
    // Tremolo oder Filter-Sweep laeuft sample-genau weiter, auch wenn der
    // Frame einbricht -- und das DH-Programm ruft dafuer gar nichts pro Frame.

    fn waveform_from(name: &str) -> Result<Waveform, String> {
        Ok(match wellenform(name, "AUDIO_LFO_NEW")? {
            "sine" => Waveform::Sine,
            "triangle" => Waveform::Triangle,
            "saw" => Waveform::Saw,
            "square" => Waveform::Pulse { width: 0.5 },
            _ => return Err("AUDIO_LFO_NEW: ein LFO rauscht nicht -- sine, square/pulse, saw oder triangle".into()),
        })
    }

    /// AUDIO_LFO_NEW(wellenform$, hz, amplitude, mitte) -> AUDIO_MOD.
    /// Schwingt zwischen `mitte - amplitude` und `mitte + amplitude`.
    pub fn lfo_new(&mut self, wave: &str, hz: f64, amp: f64, offset: f64) -> Result<i64, String> {
        let w = Self::waveform_from(wave)?;
        let h = self.manager.add_modulator(
            LfoBuilder::new()
                .waveform(w)
                .frequency(finite(hz, 1.0).max(0.0))
                .amplitude(finite(amp, 1.0))
                .offset(finite(offset, 0.0)))
            .map_err(|e| format!("AUDIO_LFO_NEW: Modulator-Limit erreicht: {}", kira_text(&e)))?;
        self.mods.push(Some(ModSlot::Lfo(h)));
        Ok((self.mods.len() - 1) as i64)
    }

    /// AUDIO_TWEENER_NEW(startwert) -> AUDIO_MOD. Faehrt auf Kommando weich zu
    /// einem Zielwert (AUDIO_TWEENER_TO) -- gut fuer Uebergaenge, die exakt
    /// getimt sein muessen (Duck beim Dialog, Filter-Sweep beim Levelwechsel).
    pub fn tweener_new(&mut self, start: f64) -> Result<i64, String> {
        let h = self.manager.add_modulator(TweenerBuilder { initial_value: finite(start, 0.0) })
            .map_err(|e| format!("AUDIO_TWEENER_NEW: Modulator-Limit erreicht: {}", kira_text(&e)))?;
        self.mods.push(Some(ModSlot::Tweener(h)));
        Ok((self.mods.len() - 1) as i64)
    }

    fn mod_slot_mut(&mut self, idx: i64, fn_: &str) -> Result<&mut ModSlot, String> {
        crate::handle::griff_mut(&mut self.mods, idx, fn_, "AUDIO_MOD", "AUDIO_MOD_FREE")
    }

    pub fn lfo_set(&mut self, idx: i64, hz: Option<f64>, amp: Option<f64>,
                   offset: Option<f64>) -> Result<(), String> {
        match self.mod_slot_mut(idx, "AUDIO_LFO_SET")? {
            ModSlot::Lfo(h) => {
                if let Some(v) = hz { h.set_frequency(finite(v, 1.0).max(0.0), tween_now()); }
                if let Some(v) = amp { h.set_amplitude(finite(v, 1.0), tween_now()); }
                if let Some(v) = offset { h.set_offset(finite(v, 0.0), tween_now()); }
                Ok(())
            }
            ModSlot::Tweener(_) => Err(
                "AUDIO_LFO_SET: dieses Handle ist ein Tweener, kein LFO".into()),
        }
    }

    pub fn lfo_waveform(&mut self, idx: i64, wave: &str) -> Result<(), String> {
        let w = Self::waveform_from(wave)?;
        match self.mod_slot_mut(idx, "AUDIO_LFO_WAVEFORM")? {
            ModSlot::Lfo(h) => { h.set_waveform(w); Ok(()) }
            ModSlot::Tweener(_) => Err(
                "AUDIO_LFO_WAVEFORM: dieses Handle ist ein Tweener, kein LFO".into()),
        }
    }

    /// AUDIO_TWEENER_TO(mod, ziel, dauer_ms[, easing$]).
    pub fn tweener_to(&mut self, idx: i64, target: f64, ms: f64,
                      easing: &str) -> Result<(), String> {
        let curve = FadeCurve::parse(easing, "AUDIO_TWEENER_TO")?;
        let tw = Tween {
            duration: std::time::Duration::from_millis(finite(ms, 0.0).max(0.0) as u64),
            easing: curve.to_kira(),
            ..Default::default()
        };
        match self.mod_slot_mut(idx, "AUDIO_TWEENER_TO")? {
            ModSlot::Tweener(h) => { h.set(finite(target, 0.0), tw); Ok(()) }
            ModSlot::Lfo(_) => Err(
                "AUDIO_TWEENER_TO: dieses Handle ist ein LFO, kein Tweener -- ein LFO \
schwingt von selbst und faehrt nicht zu einem Ziel".into()),
        }
    }

    pub fn mod_remove(&mut self, idx: i64) -> Result<(), String> {
        // Drop gibt den Modulator frei; doppelt still (die Handle-Regel).
        crate::handle::freigeben(&mut self.mods, idx, "AUDIO_MOD_REMOVE", "AUDIO_MOD")?;
        // Was er fuhr, bekommt wieder seinen festen Wert.
        let i = idx as usize;
        let weg: Vec<(String, String)> = self.mod_bindungen.iter()
            .filter(|b| b.0 == i).map(|b| (b.1.clone(), b.2.clone())).collect();
        self.mod_bindungen.retain(|b| b.0 != i);
        for (bus, ziel) in weg { self.fester_wert(&bus, &ziel)?; }
        Ok(())
    }

    /// Den festen Wert (`bus_values`) eines Bus-Parameters wieder setzen --
    /// ueber die gewoehnlichen Setter, wie AUDIO_POP.
    fn fester_wert(&mut self, bus: &str, ziel: &str) -> Result<(), String> {
        let w = self.bus_values[Self::bus_idx(bus, "AUDIO_MOD_REMOVE")?];
        match ziel {
            "volume" => self.set_bus_volume(bus, w.volume),
            "pan" => self.bus_pan(bus, w.pan),
            "filter" | "resonance" => self.set_filter(bus, w.filter_cutoff, w.filter_res),
            "reverb" => self.set_reverb(bus, w.reverb_mix, w.reverb_fb, w.reverb_damp),
            "distortion" => self.set_distortion(bus, w.dist_amount, w.dist_mix),
            _ => Ok(()),
        }
    }

    /// AUDIO_MODULATE(bus$, ziel$, mod, min, max): Bus-Parameter von einem
    /// Modulator fahren lassen. Der Wertebereich des Modulators (-1..+1 beim
    /// LFO mit Standard-Amplitude) wird auf `min..max` abgebildet.
    pub fn modulate(&mut self, bus: &str, target: &str, m: i64,
                    lo: f64, hi: f64) -> Result<(), String> {
        self.modulate_binden(bus, target, m, lo, hi)?;
        let ziel = match target.to_ascii_lowercase().as_str() {
            "lautstaerke" | "volume" => "volume",
            "cutoff" | "filter" => "filter",
            "panning" | "pan" => "pan",
            t => return self.binden_merken(m, bus, t),
        }.to_string();
        self.binden_merken(m, bus, &ziel)
    }

    /// Die Bindung merken; eine fruehere an denselben Parameter ist abgeloest.
    fn binden_merken(&mut self, m: i64, bus: &str, ziel: &str) -> Result<(), String> {
        let bus = bus.to_ascii_lowercase();
        self.mod_bindungen.retain(|b| !(b.1 == bus && b.2 == ziel));
        self.mod_bindungen.push((m as usize, bus, ziel.to_string()));
        Ok(())
    }

    fn modulate_binden(&mut self, bus: &str, target: &str, m: i64,
                       lo: f64, hi: f64) -> Result<(), String> {
        let id = crate::handle::griff(&self.mods, m, "AUDIO_MODULATE", "AUDIO_MOD", "AUDIO_MOD_FREE")?.id();
        let (lo, hi) = (finite(lo, 0.0), finite(hi, 1.0));
        let t = target.to_ascii_lowercase();
        // Die Lautstaerke sitzt auf dem TRACK, nicht in der Effektkette --
        // eigener Zweig vor dem `bus_fx`-Zugriff. Das ist das Tremolo.
        // `min`/`max` sind hier ein Faktor wie bei AUDIO_BUS_VOLUME (1.0 =
        // unveraendert), nicht Dezibel -- sonst muesste der Nutzer umrechnen.
        if t == "volume" || t == "lautstaerke" {
            let v = KValue::from_modulator(id, Mapping {
                input_range: (-1.0, 1.0),
                output_range: (db(lo.max(0.0)), db(hi.max(0.0))),
                easing: Easing::Linear,
            });
            match crate::argument::bus_mit_effekten("AUDIO_MODULATE", bus)? {
                "sfx" => self.sfx_track.set_volume(v, tween_now()),
                "music" => self.music_track.set_volume(v, tween_now()),
                _ => self.manager.main_track().set_volume(v, tween_now()),
            }
            return Ok(());
        }
        let fx = self.bus_fx(bus, "AUDIO_MODULATE")?;
        let map = |a: f64, b: f64| Mapping {
            input_range: (-1.0, 1.0), output_range: (a, b), easing: Easing::Linear,
        };
        match t.as_str() {
            // Auto-Wah / Filter-Sweep: der Klassiker.
            "filter" | "cutoff" => fx.filter.set_cutoff(
                KValue::from_modulator(id, map(lo.max(20.0), hi.max(20.0))), tween_now()),
            // Tremolo ueber den Reverb-/Distortion-Mix ist ungewoehnlich, aber
            // dieselbe Mechanik -- 0..1-Bereiche.
            "reverb" => fx.reverb.set_mix(KValue::from_modulator(
                id, Mapping { input_range: (-1.0, 1.0),
                              output_range: (Mix(lo.clamp(0.0, 1.0) as f32),
                                             Mix(hi.clamp(0.0, 1.0) as f32)),
                              easing: Easing::Linear }), tween_now()),
            // `set_drive` rechnet in Dezibel -- eigenes Mapping noetig.
            "distortion" => fx.distortion.set_drive(
                KValue::from_modulator(id, Mapping {
                    input_range: (-1.0, 1.0),
                    output_range: (Decibels(lo as f32), Decibels(hi as f32)),
                    easing: Easing::Linear,
                }), tween_now()),
            "resonance" => fx.filter.set_resonance(
                KValue::from_modulator(id, map(lo, hi)), tween_now()),
            // Auto-Pan: -1 = ganz links, +1 = ganz rechts.
            "pan" | "panning" => fx.panning.set_panning(
                KValue::from_modulator(id, Mapping {
                    input_range: (-1.0, 1.0),
                    output_range: (Panning(lo.clamp(-1.0, 1.0) as f32),
                                   Panning(hi.clamp(-1.0, 1.0) as f32)),
                    easing: Easing::Linear,
                }), tween_now()),
            other => return Err(format!(
                "AUDIO_MODULATE: unbekanntes Ziel '{}' -- erwartet volume/pan/filter/\
resonance/reverb/distortion", other)),
        }
        Ok(())
    }

    /// AUDIO_BUS_PAN(bus$, pos): feste Balance eines ganzen Busses
    /// (-1 = links, 0 = Mitte, +1 = rechts). Bisher liess sich nur ein
    /// EINZELNER Kanal pannen (AUDIO_PAN) -- nicht die Musik als Ganzes.
    pub fn bus_pan(&mut self, bus: &str, pos: f64) -> Result<(), String> {
        let bi = Self::bus_idx(bus, "AUDIO_BUS_PAN")?;
        self.bus_values[bi].pan = finite(pos, 0.0).clamp(-1.0, 1.0);
        let p = finite(pos, 0.0).clamp(-1.0, 1.0) as f32;
        let fx = self.bus_fx(bus, "AUDIO_BUS_PAN")?;
        fx.panning.set_panning(Panning(p), tween_now());
        Ok(())
    }

    pub fn clock_new(&mut self, ticks_per_second: f64) -> Result<i64, String> {
        let handle = self.manager.add_clock(ClockSpeed::TicksPerSecond(ticks_per_second))
            .map_err(|e| format!(
                "AUDIO_CLOCK_NEW: Uhr konnte nicht angelegt werden (Limit erreicht?): {}", kira_text(&e)))?;
        self.clocks.push(Some(ClockSlot { handle, ticking: false }));
        Ok((self.clocks.len() - 1) as i64)
    }

    pub fn clock_start(&mut self, idx: i64) -> Result<(), String> {
        let s = self.clock_slot_mut(idx, "AUDIO_CLOCK_START")?;
        s.handle.start();
        s.ticking = true;
        Ok(())
    }
    pub fn clock_pause(&mut self, idx: i64) -> Result<(), String> {
        let s = self.clock_slot_mut(idx, "AUDIO_CLOCK_PAUSE")?;
        s.handle.pause();
        s.ticking = false;
        Ok(())
    }
    /// Stoppt UND setzt auf Tick 0 zurueck (Kira-Semantik von `stop()` --
    /// anders als AUDIO_CLOCK_PAUSE, das die Position haelt).
    pub fn clock_stop(&mut self, idx: i64) -> Result<(), String> {
        let s = self.clock_slot_mut(idx, "AUDIO_CLOCK_STOP")?;
        s.handle.stop();
        s.ticking = false;
        Ok(())
    }
    pub fn clock_ticking(&self, idx: i64) -> Result<bool, String> {
        Ok(self.clock_slot(idx, "AUDIO_CLOCK_TICKING")?.ticking)
    }
    pub fn clock_ticks(&self, idx: i64) -> Result<i64, String> {
        Ok(self.clock_slot(idx, "AUDIO_CLOCK_TICKS")?.handle.time().ticks as i64)
    }
    pub fn clock_set_speed(&mut self, idx: i64, ticks_per_second: f64) -> Result<(), String> {
        self.clock_slot_mut(idx, "AUDIO_CLOCK_SET_SPEED")?
            .handle.set_speed(ClockSpeed::TicksPerSecond(ticks_per_second), tween_now());
        Ok(())
    }
    /// AUDIO_CLOCK_REMOVE(clock) -- gibt die Uhr frei. Kira kennt keine
    /// remove_clock()-Methode -- Entfernen laeuft ausschliesslich ueber
    /// Handle-Drop, darum ersetzt das den Vec-Slot durch `None` (Tombstone,
    /// wie UNLOADSOUND). Alles, was noch auf einen Tick DIESER Uhr wartet
    /// (AUDIO_PLAY_AT), startet danach nie mehr (Kira: WhenToStart::Never) --
    /// kein Crash, aber auch kein Nachtraeglich-Start.
    pub fn clock_remove(&mut self, idx: i64) -> Result<(), String> {
        crate::handle::freigeben(&mut self.clocks, idx, "AUDIO_CLOCK_REMOVE", "AUDIO_CLOCK").map(|_| ())
    }

    // ================= Listener/Emitter (raeumliches Audio) ===============

    fn listener_slot(&self, idx: i64, fn_: &str) -> Result<&ListenerHandle, String> {
        crate::handle::griff(&self.listeners, idx, fn_, "AUDIO_LISTENER", "AUDIO_LISTENER_FREE")
    }
    fn listener_slot_mut(&mut self, idx: i64, fn_: &str) -> Result<&mut ListenerHandle, String> {
        crate::handle::griff_mut(&mut self.listeners, idx, fn_, "AUDIO_LISTENER", "AUDIO_LISTENER_FREE")
    }
    fn emitter_slot_mut(&mut self, idx: i64, fn_: &str) -> Result<&mut SpatialTrackHandle, String> {
        let frei = if idx >= 0 && self.emitter_mit_hoerer.get(idx as usize).copied().unwrap_or(false) {
            "AUDIO_LISTENER_FREE"
        } else { "AUDIO_EMITTER_FREE" };
        crate::handle::griff_mut(&mut self.emitters, idx, fn_, "AUDIO_EMITTER", frei)
    }

    /// AUDIO_LISTENER_NEW(x, y, z) -> AUDIO_LISTENER -- das "Ohr" der Szene
    /// (typischerweise die Kamera-/Spielerposition). Orientierung startet
    /// unrotiert (blickt -Z); AUDIO_LISTENER_SET_ORIENTATION dreht um Y (Yaw).
    pub fn listener_new(&mut self, x: f64, y: f64, z: f64) -> Result<i64, String> {
        let handle = self.manager.add_listener(vec3(x, y, z), yaw_quat(0.0))
            .map_err(|e| format!(
                "AUDIO_LISTENER_NEW: Listener konnte nicht angelegt werden (Limit erreicht?): {}", kira_text(&e)))?;
        self.listeners.push(Some(handle));
        Ok((self.listeners.len() - 1) as i64)
    }
    pub fn listener_set_position(&mut self, idx: i64, x: f64, y: f64, z: f64) -> Result<(), String> {
        self.listener_slot_mut(idx, "AUDIO_LISTENER_SET_POSITION")?
            .set_position(vec3(x, y, z), tween_now());
        Ok(())
    }
    /// `yaw_deg`: Drehung um die Y-Achse in Grad (0 = blickt -Z, Kira-Default).
    pub fn listener_set_orientation(&mut self, idx: i64, yaw_deg: f64) -> Result<(), String> {
        self.listener_slot_mut(idx, "AUDIO_LISTENER_SET_ORIENTATION")?
            .set_orientation(yaw_quat(yaw_deg), tween_now());
        Ok(())
    }
    /// AUDIO_LISTENER_REMOVE -- Kira hat kein remove_listener(), nur Handle-
    /// Drop. Die Emitter dieses Listeners gehen mit (wie die Widgets eines
    /// Fensters): ohne ihn haetten sie keine sinnvolle Rechnung mehr. Bis
    /// 2026.54 spielten sie still weiter, undefiniert (Bericht 3, D8).
    pub fn listener_remove(&mut self, idx: i64) -> Result<(), String> {
        let weg = crate::handle::freigeben(&mut self.listeners, idx, "AUDIO_LISTENER_REMOVE", "AUDIO_LISTENER")?;
        if weg.is_some() {
            for (k, &l) in self.emitter_hoerer.iter().enumerate() {
                if l == idx {
                    if let Some(e) = self.emitters.get_mut(k) {
                        if e.take().is_some() { self.emitter_mit_hoerer[k] = true; }
                    }
                }
            }
        }
        Ok(())
    }

    /// AUDIO_EMITTER_NEW(listener, x, y, z[, min_dist[, max_dist]]) ->
    /// AUDIO_EMITTER -- ein raeumlicher Sub-Track (eigene Mini-Bus), an einen
    /// Listener + Position gebunden. Kira berechnet Lautstaerke-Abnahme
    /// (linear zwischen min_dist=laut/max_dist=lautlos) und Stereo-Panning aus
    /// der Position relativ zum Listener selbst -- keine eigene DSP noetig.
    /// Laeuft auf dem SFX-Bus (Effekte/Busse gelten weiterhin).
    pub fn emitter_new(&mut self, listener_idx: i64, x: f64, y: f64, z: f64,
                       min_dist: f64, max_dist: f64) -> Result<i64, String> {
        let listener_id = self.listener_slot(listener_idx, "AUDIO_EMITTER_NEW")?.id();
        let builder = SpatialTrackBuilder::new()
            .distances((min_dist as f32, max_dist.max(min_dist + 0.01) as f32));
        let handle = self.sfx_track.add_spatial_sub_track(listener_id, vec3(x, y, z), builder)
            .map_err(|e| format!(
                "AUDIO_EMITTER_NEW: Emitter konnte nicht angelegt werden (Limit erreicht?): {}", kira_text(&e)))?;
        self.emitters.push(Some(handle));
        self.emitter_hoerer.push(listener_idx);
        self.emitter_mit_hoerer.push(false);
        Ok((self.emitters.len() - 1) as i64)
    }
    pub fn emitter_set_position(&mut self, idx: i64, x: f64, y: f64, z: f64) -> Result<(), String> {
        self.emitter_slot_mut(idx, "AUDIO_EMITTER_SET_POSITION")?
            .set_position(vec3(x, y, z), tween_now());
        Ok(())
    }
    /// AUDIO_EMITTER_REMOVE -- wie bei Clock/Listener: Kira entfernt spatiale
    /// Sub-Tracks nur per Handle-Drop.
    pub fn emitter_remove(&mut self, idx: i64) -> Result<(), String> {
        crate::handle::freigeben(&mut self.emitters, idx, "AUDIO_EMITTER_REMOVE", "AUDIO_EMITTER").map(|_| ())
    }

    /// AUDIO_PLAY_ON(sound, emitter[, loops[, volume[, fade_in_ms[, easing$]]]])
    /// -- wie AUDIO_PLAY, aber der Sound startet auf dem raeumlichen Emitter-
    /// Track statt dem flachen SFX-Bus (Panning/Lautstaerke folgen der
    /// Emitter-Position relativ zum gebundenen Listener). Der SoundSlot-
    /// Handle ist danach identisch nutzbar (AUDIO_STOP/PAUSE/VOLUME/...) --
    /// `StaticSoundHandle` unterscheidet nicht, von welchem Track-Typ es kommt.
    pub fn ch_play_on(&mut self, idx: i64, emitter_idx: i64, loops: i64, volume: f64,
                      fade_in_ms: i64, easing: &str) -> Result<i64, String> {
        let curve = FadeCurve::parse(easing, "AUDIO_PLAY_ON")?;
        let vol = lautstaerke(volume, "AUDIO_PLAY_ON")?;
        { let s = self.slot_mut(idx, "AUDIO_PLAY_ON")?;
          if let Some(h) = s.handle.as_mut() { h.stop(tween_now()); }
          s.weitere_stoppen();
          s.start = None; }
        let mut settings = StaticSoundSettings::new();
        if loops < 0 { settings = settings.loop_region(0.0..); }
        settings = settings.volume(if fade_in_ms > 0 { Decibels::SILENCE } else { db(vol) });
        let data = self.spieldaten(idx, "AUDIO_PLAY_ON", loops < 0)?.with_settings(settings);
        let emitter = self.emitter_slot_mut(emitter_idx, "AUDIO_PLAY_ON")?;
        let mut handle = emitter.play(data).map_err(|e| format!("AUDIO_PLAY_ON: {}", kira_text(&e)))?;
        if fade_in_ms > 0 { handle.set_volume(db(vol), tween_ms_eased(fade_in_ms, curve)); }
        let s = self.slot_mut(idx, "AUDIO_PLAY_ON")?;
        s.handle = Some(handle);
        s.vol = vol as f32;
        s.loops = if loops < 0 { -1 } else { loops };
        s.pan_anim = None;
        s.pan = PanLage::MITTE;
        Ok(idx)
    }

    // ================= FFT =================
    /// Fuellt `out` mit B logarithmisch verteilten Band-Pegeln (0..1).
    pub fn fft_bands(&mut self, out: &mut [f32]) {
        let mut proben = [0.0f32; FFT_N];
        {
            let ring = SAMPLES.lock().unwrap_or_else(|e| e.into_inner());
            let start = (ring.pos + RING - FFT_N) % RING;
            for (i, p) in proben.iter_mut().enumerate() { *p = ring.buf[(start + i) % RING]; }
        }
        let dt = vergangen(&mut self.fft_zuletzt);
        baender_rechnen(&proben, &mut self.bands, &mut self.agc, dt, out);
    }

    // ================= Lo-Fi =================
    pub fn set_lofi(&mut self, on: bool, bits: u32, cutoff: f64) {
        self.lofi = on;
        self.lofi_bits = bits.clamp(1, 16);
        self.lofi_cutoff = cutoff.max(0.0);
        self.sample_cache.clear();
    }

    // ================= Mixer-Busse =================
    /// AUDIO_BUS_VOLUME(bus$, vol) -- Master-Lautstaerke eines Busses
    /// ("sfx", "music", "master"), 0..1. Multipliziert sich mit den
    /// einzelnen Sound-/Musik-Volumes (Kira-Mixer).
    pub fn set_bus_volume(&mut self, bus: &str, v: f64) -> Result<(), String> {
        let vol = lautstaerke(v, "AUDIO_BUS_VOLUME")?;
        let bus = crate::argument::bus("AUDIO_BUS_VOLUME", bus)?;
        if bus == "speech" {
            self.speech_bus = vol as f32;
            self.speech_track.set_volume(db(vol), tween_now());
            return Ok(());
        }
        self.bus_values[Self::bus_idx(bus, "AUDIO_BUS_VOLUME")?].volume = vol;
        match bus {
            "sfx" => { self.sfx_bus = vol as f32; self.sfx_track.set_volume(db(vol), tween_now()); }
            "music" => { self.music_bus = vol as f32; self.music_track.set_volume(db(vol), tween_now()); }
            _ => {
                self.master_bus = vol as f32;
                MASTER_GAIN.store((vol as f32).to_bits(), Relaxed);
                self.manager.main_track().set_volume(db(vol), tween_now());
            }
        }
        Ok(())
    }
    pub fn get_bus_volume(&self, bus: &str) -> Result<f64, String> {
        Ok(match crate::argument::bus("AUDIO_BUS_GET_VOLUME", bus)? {
            "sfx" => self.sfx_bus,
            "music" => self.music_bus,
            "master" => self.master_bus,
            _ => self.speech_bus,
        } as f64)
    }

    /// Bus-Name -> Index in `bus_values` (0 sfx, 1 music, 2 master).
    fn bus_idx(bus: &str, fn_: &str) -> Result<usize, String> {
        match crate::argument::bus_mit_effekten(fn_, bus)? {
            "sfx" => Ok(0), "music" => Ok(1), _ => Ok(2),
        }
    }

    // --- AUDIO_PUSH / AUDIO_POP -------------------------------------------
    /// Alle Bus-Einstellungen auf den Stapel legen.
    ///
    /// Gedacht fuer denselben Fall wie `GFX_PUSH`: eine Szene haengt Effekte in
    /// einen Bus und soll sie beim Verlassen nicht dort lassen. Enthalten sind
    /// Lautstaerke, Balance, Filter, Hall, Echo, Verzerrer, Kompressor und EQ
    /// aller drei Busse.
    ///
    /// **Nicht enthalten:** was gerade SPIELT (Sounds, Musik, Kanaele) und die
    /// Modulatoren selbst. Eine laufende Modulation auf einem der obigen
    /// Parameter wird beim POP aber ABGELOEST, weil das Zurueckschreiben
    /// denselben Kira-Parameter beschreibt wie `AUDIO_MODULATE` -- der
    /// Modulator laeuft dann weiter, wirkt aber nicht mehr auf diesen Bus.
    /// `false` ab 64 Ebenen -- der Befehl meldet das (bis 2026.53 wurde es
    /// still verschluckt, und erst ein spaeteres AUDIO_POP fiel auf).
    pub fn audio_push(&mut self) -> bool {
        if self.audio_stack.len() >= 64 { return false; }
        self.audio_stack.push((self.bus_values, self.speech_bus));
        true
    }

    /// Bus-Einstellungen zurueckholen. `false`, wenn der Stapel leer ist.
    pub fn audio_pop(&mut self) -> Result<bool, String> {
        let Some((werte, sprache)) = self.audio_stack.pop() else { return Ok(false) };
        // Die Setter loesen jede Modulation ab (siehe unten).
        self.mod_bindungen.clear();
        // Ueber die normalen Setter zurueckschreiben -- so landet alles auch
        // wirklich bei Kira (und loest nebenbei Modulationen ab).
        for (i, name) in ["sfx", "music", "master"].iter().enumerate() {
            let w = werte[i];
            self.set_bus_volume(name, w.volume)?;
            self.bus_pan(name, w.pan)?;
            self.set_filter(name, w.filter_cutoff, w.filter_res)?;
            self.set_reverb(name, w.reverb_mix, w.reverb_fb, w.reverb_damp)?;
            self.set_delay(name, w.delay_mix, w.delay_fb, w.delay_time)?;
            self.set_distortion(name, w.dist_amount, w.dist_mix)?;
            self.set_compressor(name, w.comp_thresh, w.comp_ratio, w.comp_makeup)?;
            self.set_eq(name, w.eq_freq, w.eq_gain, w.eq_q)?;
        }
        self.set_bus_volume("speech", sprache as f64)?;
        Ok(true)
    }

    pub fn audio_depth(&self) -> i64 { self.audio_stack.len() as i64 }

    fn bus_fx(&mut self, bus: &str, fn_: &str) -> Result<&mut BusFx, String> {
        match crate::argument::bus_mit_effekten(fn_, bus)? {
            "sfx" => Ok(&mut self.sfx_fx),
            "music" => Ok(&mut self.music_fx),
            _ => Ok(&mut self.master_fx),
        }
    }

    /// AUDIO_FILTER(bus$, cutoff_hz[, resonance]) -- Tiefpass auf einem Bus.
    /// cutoff_hz <= 0 oder >= 20000 = offen (Effekt aus). resonance 0..1
    /// (Betonung um den Cutoff -- der "weeoow"-SID/Acid-Charakter).
    pub fn set_filter(&mut self, bus: &str, cutoff_hz: f64, resonance: f64) -> Result<(), String> {
        let c = if cutoff_hz <= 0.0 { 20000.0 } else { cutoff_hz.clamp(20.0, 20000.0) };
        let r = resonance.clamp(0.0, 1.0);
        let bi = Self::bus_idx(bus, "AUDIO_FILTER")?;
        self.bus_values[bi].filter_cutoff = c;
        self.bus_values[bi].filter_res = r;
        let fx = self.bus_fx(bus, "AUDIO_FILTER")?;
        fx.filter.set_cutoff(c, tween_now());
        fx.filter.set_resonance(r, tween_now());
        Ok(())
    }

    /// AUDIO_REVERB(bus$, mix[, feedback[, damping]]) -- Hall auf einem Bus.
    /// mix 0..1 (0 = aus), feedback 0..1 (Nachhall-Laenge), damping 0..1
    /// (Hoehen-Daempfung). Fuer Hoehlen/Hallen.
    pub fn set_reverb(&mut self, bus: &str, mix: f64, feedback: f64, damping: f64) -> Result<(), String> {
        let bi = Self::bus_idx(bus, "AUDIO_REVERB")?;
        self.bus_values[bi].reverb_mix = mix.clamp(0.0, 1.0);
        self.bus_values[bi].reverb_fb = feedback.clamp(0.0, 1.0);
        self.bus_values[bi].reverb_damp = damping.clamp(0.0, 1.0);
        let fx = self.bus_fx(bus, "AUDIO_REVERB")?;
        fx.reverb.set_mix(Mix(mix.clamp(0.0, 1.0) as f32), tween_now());
        fx.reverb.set_feedback(feedback.clamp(0.0, 1.0), tween_now());
        fx.reverb.set_damping(damping.clamp(0.0, 1.0), tween_now());
        Ok(())
    }

    /// AUDIO_DELAY(bus$, mix[, feedback[, time_ms]]) -- Echo auf einem Bus.
    /// mix 0..1 (0 = aus), feedback 0..0.95 (Abfall pro Wiederholung), time_ms
    /// = Echo-Zeit (zur Laufzeit aenderbar, 1..4000; <=0 = unveraendert lassen).
    pub fn set_delay(&mut self, bus: &str, mix: f64, feedback: f64, time_ms: i64) -> Result<(), String> {
        let bi = Self::bus_idx(bus, "AUDIO_DELAY")?;
        self.bus_values[bi].delay_mix = mix.clamp(0.0, 1.0);
        self.bus_values[bi].delay_fb = feedback.clamp(0.0, 0.95);
        if time_ms > 0 { self.bus_values[bi].delay_time = time_ms; }
        let d = &self.bus_fx(bus, "AUDIO_DELAY")?.delay;
        d.mix.store((mix.clamp(0.0, 1.0) as f32).to_bits(), Relaxed);
        d.feedback.store((feedback.clamp(0.0, 0.95) as f32).to_bits(), Relaxed);
        if time_ms > 0 {
            d.delay_ms.store((time_ms.clamp(1, (DELAY_MAX_S * 1000.0) as i64)) as u32, Relaxed);
        }
        Ok(())
    }

    /// AUDIO_DISTORTION(bus$, amount[, mix]) -- Overdrive/Fuzz auf einem Bus.
    /// amount 0..1 -> 0..36 dB Drive in den Clipper; amount<=0 = aus. mix
    /// 0..1 (Default 1.0 = voll verzerrt).
    pub fn set_distortion(&mut self, bus: &str, amount: f64, mix: f64) -> Result<(), String> {
        let bi = Self::bus_idx(bus, "AUDIO_DISTORTION")?;
        self.bus_values[bi].dist_amount = amount.clamp(0.0, 1.0);
        self.bus_values[bi].dist_mix = mix.clamp(0.0, 1.0);
        let drive_db = (amount.clamp(0.0, 1.0) * 36.0) as f32;
        let m = if amount <= 0.0 { 0.0 } else { mix.clamp(0.0, 1.0) as f32 };
        let fx = self.bus_fx(bus, "AUDIO_DISTORTION")?;
        fx.distortion.set_drive(Decibels(drive_db), tween_now());
        fx.distortion.set_mix(Mix(m), tween_now());
        Ok(())
    }

    /// AUDIO_COMPRESSOR(bus$, threshold_db, ratio[, makeup_db]) -- Dynamik-
    /// Kompressor (Glue/Pump). threshold_db typ. -24..0, ratio >= 1 (1 = aus),
    /// makeup_db hebt den Pegel danach an. ratio<=1 schaltet den Effekt aus.
    pub fn set_compressor(&mut self, bus: &str, threshold_db: f64, ratio: f64, makeup_db: f64) -> Result<(), String> {
        let bi = Self::bus_idx(bus, "AUDIO_COMPRESSOR")?;
        self.bus_values[bi].comp_thresh = threshold_db;
        self.bus_values[bi].comp_ratio = ratio;
        self.bus_values[bi].comp_makeup = makeup_db;
        let active = ratio > 1.0;
        let fx = self.bus_fx(bus, "AUDIO_COMPRESSOR")?;
        fx.compressor.set_threshold(threshold_db, tween_now());
        fx.compressor.set_ratio(ratio.max(1.0), tween_now());
        fx.compressor.set_makeup_gain(Decibels(makeup_db as f32), tween_now());
        fx.compressor.set_mix(Mix(if active { 1.0 } else { 0.0 }), tween_now());
        Ok(())
    }

    /// AUDIO_EQ(bus$, freq_hz, gain_db[, q]) -- parametrischer Glocken-EQ
    /// (eine Band) auf einem Bus. gain_db 0 = transparent (kein Effekt),
    /// >0 anheben / <0 absenken; q = Bandbreite (hoeher = schmaler).
    pub fn set_eq(&mut self, bus: &str, freq_hz: f64, gain_db: f64, q: f64) -> Result<(), String> {
        let bi = Self::bus_idx(bus, "AUDIO_EQ")?;
        self.bus_values[bi].eq_freq = freq_hz.clamp(20.0, 20000.0);
        self.bus_values[bi].eq_gain = gain_db;
        self.bus_values[bi].eq_q = q;
        let f = freq_hz.clamp(20.0, 20000.0);
        let fx = self.bus_fx(bus, "AUDIO_EQ")?;
        fx.eq.set_frequency(f, tween_now());
        fx.eq.set_gain(Decibels(gain_db as f32), tween_now());
        fx.eq.set_q(q.max(0.05), tween_now());
        Ok(())
    }

    // ================= Core SFX =================
    pub fn load_sound(&mut self, path: &str) -> Result<i64, String> {
        // Ein Alias aus LOAD_ASSETS ist kein Pfad.
        if let Some(&h) = self.klang_cache.get(path) {
            if self.sound_lebt(h) && !std::path::Path::new(path).exists() { return Ok(h); }
        }
        let resolved = crate::builtins::resolve_asset_path(path);
        // Der Cache gilt, solange die Datei dieselbe ist (wie bei LOADIMAGE).
        let stand = std::fs::metadata(&resolved).ok().map(|m| (m.len(), m.modified().ok()));
        let abs = std::fs::canonicalize(&resolved).ok().map(|p| p.to_string_lossy().to_string());
        let treffer = self.klang_cache.get(&resolved).or_else(|| abs.as_ref().and_then(|p| self.klang_cache.get(p))).copied();
        if let Some(h) = treffer {
            let gleich = match (self.klang_stand.get(&h), stand) { (Some(alt), Some(jetzt)) => *alt == jetzt, _ => true };
            if gleich && self.sound_lebt(h) { return Ok(h); }
        }
        crate::builtins::datei_da(&resolved, "LOADSOUND")?;
        let data = static_von_pfad(&resolved)
            .map_err(|e| format!("LOADSOUND: {}", e))?;
        let h = self.push_slot(data, 1.0);
        if let Some(st) = stand { self.klang_stand.insert(h, st); }
        self.klang_cache.insert(resolved.clone(), h);
        if let Some(abs) = abs { self.klang_cache.insert(abs, h); }
        Ok(h)
    }

    /// Ein Name aus dem Manifest von LOAD_ASSETS fuer einen geladenen Klang.
    pub fn klang_alias(&mut self, alias: &str, h: i64) { self.klang_cache.insert(alias.to_string(), h); }

    pub fn play_sound(&mut self, idx: i64, loops: i64, volume: f64) -> Result<(), String> {
        self.start_slot(idx, "PLAYSOUND", volume, loops, 0, FadeCurve::Linear)
    }

    pub fn stop_sound(&mut self, idx: i64) -> Result<(), String> {
        let s = self.slot_mut(idx, "STOPSOUND")?;
        for h in s.alle() { h.stop(tween_now()); }
        Ok(())
    }

    // ================= Tone-Generation =================
    pub fn tone(&mut self, freq: f64, dur_ms: i64, waveform: &str, volume: f64) -> Result<i64, String> {
        lautstaerke(volume, "AUDIO_TONE")?;
        if freq <= 0.0 { return Err("AUDIO_TONE: freq_hz muss > 0 sein".into()); }
        if dur_ms <= 0 { return Err("AUDIO_TONE: duration_ms muss > 0 sein".into()); }
        let wf = wellenform(waveform, "AUDIO_TONE")?.to_string();
        let sr: u32 = 44100;
        let n = (sr as f64 * dur_ms as f64 / 1000.0) as usize;
        if n == 0 { return Err("AUDIO_TONE: duration_ms zu klein fuer Sample-Rate".into()); }
        let mut buf = vec![0.0f64; n];
        for (i, b) in buf.iter_mut().enumerate() {
            *b = waveform_value(&wf, freq, i as f64 / sr as f64);
        }
        let data = self.make_data_mono(&buf, volume, sr);
        let schleife = self.mono_daten(&buf, volume, sr, false);
        let idx = self.push_slot(data, 1.0);
        self.sounds[idx as usize].schleife = Some(schleife);
        Ok(idx)
    }

    pub fn noise(&mut self, dur_ms: i64, volume: f64) -> Result<i64, String> {
        lautstaerke(volume, "AUDIO_NOISE")?;
        if dur_ms <= 0 { return Err("AUDIO_NOISE: duration_ms muss > 0 sein".into()); }
        let sr: u32 = 44100;
        let n = (sr as f64 * dur_ms as f64 / 1000.0) as usize;
        if n == 0 { return Err("AUDIO_NOISE: duration_ms zu klein fuer Sample-Rate".into()); }
        let mut buf = vec![0.0f64; n];
        for b in buf.iter_mut() { *b = rng_uniform(); }
        let data = self.make_data_mono(&buf, volume, sr);
        let schleife = self.mono_daten(&buf, volume, sr, false);
        let idx = self.push_slot(data, 1.0);
        self.sounds[idx as usize].schleife = Some(schleife);
        Ok(idx)
    }

    /// Die Daten eines Slots zum Abspielen: endlos die ohne Blenden, wo es
    /// sie gibt (`SoundSlot::schleife`), sonst die gewoehnlichen.
    fn spieldaten(&self, idx: i64, fn_: &str, endlos: bool) -> Result<StaticSoundData, String> {
        let s = self.slot(idx, fn_)?;
        let data = s.data.as_ref()
            .ok_or_else(|| crate::handle::frei_meldung(fn_, "SOUND", idx, "SOUND_FREE"))?;
        Ok(if endlos { s.schleife.as_ref().unwrap_or(data) } else { data }.clone())
    }

    /// AUDIO_NOTE -- eine MUSIKALISCHE Note, kein Effekt.
    ///
    /// Der Unterschied zu `sfx`: dort sind Attack/Sustain/Decay drei ZEITEN,
    /// die zusammen die Dauer ergeben; ein Sustain-PEGEL fehlt, und ein Klang
    /// kann nicht "gehalten und dann losgelassen" werden. Ein Instrument in
    /// einem Tracker braucht genau das: `dauer_ms` ist die gehaltene Zeit
    /// (bis zur naechsten Note), der Pegel faellt nach dem Decay auf
    /// `sustain` und bleibt dort, und das Ausklingen (`release_ms`) kommt
    /// HINTEN DRAN -- es ueberlappt also die naechste Note, wie bei jedem
    /// echten Synthesizer. Die Laenge des Klangs ist damit
    /// `dauer_ms + release_ms`.
    ///
    /// `slide_halbtoene` gleitet exponentiell vom Grundton zum Ziel ueber die
    /// gehaltene Zeit (musikalisch: ein Portamento in Halbtoenen), nicht
    /// linear in Hz/s wie bei `sfx`. `detune_cents` legt eine zweite, leicht
    /// verstimmte Schicht darunter (Chorus) -- das macht aus einer nackten
    /// Wellenform ein Instrument.
    #[allow(clippy::too_many_arguments)]
    pub fn note(&mut self, waveform: &str, freq: f64, dauer_ms: i64,
                attack_ms: i64, decay_ms: i64, sustain: f64, release_ms: i64,
                volume: f64, vib_depth: f64, vib_speed: f64,
                detune_cents: f64, slide_halbtoene: f64) -> Result<i64, String> {
        lautstaerke(volume, "AUDIO_NOTE")?;
        let wf = wellenform(waveform, "AUDIO_NOTE")?.to_string();
        if wf != "noise" && !(freq > 0.0 && freq.is_finite()) {
            return Err("AUDIO_NOTE: freq muss > 0 sein".into());
        }
        if !(1..=600_000).contains(&dauer_ms) {
            return Err("AUDIO_NOTE: duration_ms muss 1..600000 sein".into());
        }
        if attack_ms < 0 || decay_ms < 0 || release_ms < 0 {
            return Err("AUDIO_NOTE: attack/decay/release muessen >= 0 sein".into());
        }
        if release_ms > 60_000 {
            return Err("AUDIO_NOTE: release_ms muss <= 60000 sein".into());
        }
        if !(-120.0..=120.0).contains(&slide_halbtoene) || !slide_halbtoene.is_finite() {
            return Err("AUDIO_NOTE: slide_halbtoene muss -120..120 sein".into());
        }
        let sr: u32 = 44100;
        let buf = build_note_buffer(&wf, freq, dauer_ms, attack_ms, decay_ms, sustain,
                                    release_ms, vib_depth, vib_speed, detune_cents,
                                    slide_halbtoene, sr);
        let data = self.make_data_mono(&buf, volume, sr);
        Ok(self.push_slot(data, 1.0))
    }

    /// AUDIO_RECORD_START([max_sekunden]) -- den fertigen Mix mitschneiden
    /// (hoechstens `max_sekunden`, Vorgabe 600). Ein laufender Mitschnitt
    /// beginnt von vorn.
    pub fn record_start(&mut self, max_s: f64) -> Result<(), String> {
        if !(max_s > 0.0 && max_s <= 3600.0) {
            return Err("AUDIO_RECORD_START: max_sekunden muss 0 < x <= 3600 sein".into());
        }
        let max = (TAP_RATE.load(Relaxed) as f64 * max_s) as usize;
        *AUFNAHME.lock().map_err(|_| "AUDIO_RECORD_START: Aufnahme gesperrt".to_string())? =
            Some(Aufnahme { frames: Vec::with_capacity(max.min(48000 * 60)), max });
        Ok(())
    }
    /// AUDIO_RECORD_STOP() -> SOUND -- den Mitschnitt beenden und als Klang
    /// liefern (Stereo, Abtastrate des Geraets).
    pub fn record_stop(&mut self) -> Result<i64, String> {
        let a = AUFNAHME.lock().map_err(|_| "AUDIO_RECORD_STOP: Aufnahme gesperrt".to_string())?.take()
            .ok_or_else(|| "AUDIO_RECORD_STOP: es laeuft kein Mitschnitt -- erst AUDIO_RECORD_START".to_string())?;
        let frames: Arc<[Frame]> = if a.frames.is_empty() {
            vec![Frame { left: 0.0, right: 0.0 }; 1].into()
        } else { a.frames.into() };
        let data = StaticSoundData { sample_rate: TAP_RATE.load(Relaxed), frames,
                                     settings: StaticSoundSettings::new(), slice: None };
        Ok(self.push_slot(data, 1.0))
    }
    /// AUDIO_PEAK() -- hoechster Ausschlag am Master seit dem letzten Aufruf,
    /// nach der Master-Lautstaerke; ueber 1.0 heisst Uebersteuern.
    pub fn peak(&self) -> f64 {
        f32::from_bits(PEAK.swap(0, Relaxed)) as f64
    }
    pub fn recording(&self) -> bool {
        AUFNAHME.lock().map(|a| a.is_some()).unwrap_or(false)
    }

    /// AUDIO_SOUND_NEW(dauer_ms) -- Stille, in die AUDIO_SOUND_MIX mischt.
    pub fn sound_new(&mut self, dauer_ms: i64) -> Result<i64, String> {
        if !(1..=600_000).contains(&dauer_ms) {
            return Err("AUDIO_SOUND_NEW: duration_ms muss 1..600000 sein".into());
        }
        let sr: u32 = 44100;
        let n = (sr as f64 * dauer_ms as f64 / 1000.0) as usize;
        let frames: Arc<[Frame]> = vec![Frame { left: 0.0, right: 0.0 }; n].into();
        let data = StaticSoundData { sample_rate: sr, frames, settings: StaticSoundSettings::new(), slice: None };
        Ok(self.push_slot(data, 1.0))
    }

    /// AUDIO_SOUND_MIX(ziel, quelle, offset_ms[, vol[, pan]]) -- die Quelle
    /// ab `offset_ms` in das Ziel ADDIEREN. Das ist der Schritt, den ein
    /// Tracker fuer seinen WAV-Export braucht und den es bis dahin nicht gab:
    /// jeder Klang war eine Einbahnstrasse (bauen, abspielen, sichern), aber
    /// zwei Klaenge liessen sich nicht zu einem machen.
    ///
    /// Es wird NICHT geklemmt -- was ueber 1.0 hinausgeht, bleibt stehen,
    /// damit `AUDIO_SOUND_NORMALIZE` am Ende die lauteste Stelle findet;
    /// zwischendurch zu klemmen wuerde jede Ueberlagerung verzerren. Was
    /// ueber das Ende des Ziels hinausragt, faellt weg (ein Ausklingen hinter
    /// dem letzten Takt ist normal, kein Fehler). `pan` (-1..+1, Equal-Power)
    /// verteilt die Quelle als Mono auf links/rechts; OHNE `pan` bleiben ihre
    /// eigenen Kanaele, wie sie sind.
    pub fn sound_mix(&mut self, ziel: i64, quelle: i64, offset_ms: f64, vol: f64,
                     pan: Option<f64>) -> Result<(), String> {
        if ziel == quelle {
            return Err("AUDIO_SOUND_MIX: ziel und quelle sind derselbe Klang".into());
        }
        if !(offset_ms >= 0.0 && offset_ms.is_finite()) {
            return Err("AUDIO_SOUND_MIX: offset_ms muss >= 0 sein".into());
        }
        let (src_frames, src_sr) = {
            let s = self.slot(quelle, "AUDIO_SOUND_MIX")?;
            let d = s.data.as_ref()
                .ok_or_else(|| crate::handle::frei_meldung("AUDIO_SOUND_MIX", "SOUND", quelle, "SOUND_FREE"))?;
            (d.frames.clone(), d.sample_rate)
        };
        let (gl, gr, mono) = match pan {
            None => (1.0f32, 1.0f32, false),
            Some(p) => {
                let p = p.clamp(-1.0, 1.0);
                let ang = (p + 1.0) * 0.25 * PI64;
                (ang.cos() as f32, ang.sin() as f32, true)
            }
        };
        let v = vol as f32;
        let z = self.slot_mut(ziel, "AUDIO_SOUND_MIX")?;
        let d = z.data.as_mut()
            .ok_or_else(|| crate::handle::frei_meldung("AUDIO_SOUND_MIX", "SOUND", ziel, "SOUND_FREE"))?;
        let dst_sr = d.sample_rate;
        let start = (offset_ms / 1000.0 * dst_sr as f64).round() as usize;
        // Der Puffer ist ein Arc: solange niemand sonst ihn haelt (der Klang
        // spielt nicht), schreiben wir hinein. Sonst eine Kopie -- teurer,
        // aber richtig; ein Klang, der gerade spielt, darf sich nicht unter
        // dem Audio-Faden aendern.
        if Arc::get_mut(&mut d.frames).is_none() {
            d.frames = d.frames.to_vec().into();
        }
        let dst = Arc::get_mut(&mut d.frames).expect("frames eben exklusiv gemacht");
        let n_dst = dst.len();
        if start >= n_dst { return Ok(()); }
        let step = src_sr as f64 / dst_sr as f64;      // Abtastraten angleichen
        let n_src = src_frames.len();
        if n_src == 0 { return Ok(()); }
        let n_out = ((n_src as f64 / step).floor() as usize).min(n_dst - start);
        for i in 0..n_out {
            let pos = i as f64 * step;
            let j = pos.floor() as usize;
            let frac = (pos - j as f64) as f32;
            let a = src_frames[j.min(n_src - 1)];
            let b = src_frames[(j + 1).min(n_src - 1)];
            let (mut l, mut r) = (a.left + (b.left - a.left) * frac,
                                  a.right + (b.right - a.right) * frac);
            if mono { let m = 0.5 * (l + r); l = m; r = m; }
            let o = &mut dst[start + i];
            o.left += l * v * gl;
            o.right += r * v * gr;
        }
        Ok(())
    }

    /// AUDIO_SOUND_NORMALIZE(sound[, spitze]) -- die lauteste Stelle auf
    /// `spitze` bringen (Vorgabe 1.0), in beide Richtungen. Liefert den
    /// Faktor. Ein stiller Klang bleibt still (Faktor 1).
    pub fn sound_normalize(&mut self, idx: i64, spitze: f64) -> Result<f64, String> {
        if !(spitze > 0.0 && spitze <= 1.0) {
            return Err("AUDIO_SOUND_NORMALIZE: spitze muss > 0 und <= 1 sein".into());
        }
        let z = self.slot_mut(idx, "AUDIO_SOUND_NORMALIZE")?;
        let d = z.data.as_mut()
            .ok_or_else(|| crate::handle::frei_meldung("AUDIO_SOUND_NORMALIZE", "SOUND", idx, "SOUND_FREE"))?;
        let peak = d.frames.iter().fold(0.0f32, |m, f| m.max(f.left.abs()).max(f.right.abs()));
        if peak <= 0.0 { return Ok(1.0); }
        let faktor = spitze as f32 / peak;
        if Arc::get_mut(&mut d.frames).is_none() {
            d.frames = d.frames.to_vec().into();
        }
        for f in Arc::get_mut(&mut d.frames).expect("frames eben exklusiv gemacht").iter_mut() {
            f.left *= faktor; f.right *= faktor;
        }
        Ok(faktor as f64)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sfx(&mut self, waveform: &str, base_freq: f64, slide: f64,
               attack_ms: i64, sustain_ms: i64, decay_ms: i64,
               vib_depth: f64, vib_speed: f64, volume: f64,
               stereo_width: f64,
               duty: f64, pwm_depth: f64, pwm_speed: f64,
               flt_cutoff: f64, flt_sweep: f64, flt_res: f64) -> Result<i64, String> {
        lautstaerke(volume, "AUDIO_SFX")?;
        let fx = SidFx { duty, pwm_depth, pwm_speed, flt_cutoff, flt_sweep, flt_res };
        let wf = wellenform(waveform, "AUDIO_SFX")?.to_string();
        if attack_ms < 0 || sustain_ms < 0 || decay_ms < 0 {
            return Err("AUDIO_SFX: Attack/Sustain/Decay muessen >= 0 sein".into());
        }
        let total_ms = (attack_ms + sustain_ms + decay_ms).max(1);
        let sr: u32 = 44100;
        let n = (sr as f64 * total_ms as f64 / 1000.0) as usize;
        if n == 0 { return Err("AUDIO_SFX: Gesamtdauer zu klein".into()); }
        let na = (n as f64 * attack_ms as f64 / total_ms as f64) as usize;
        let nd = (n as f64 * decay_ms as f64 / total_ms as f64) as usize;
        let left = build_sfx_buffer(&wf, base_freq, slide, n, na, nd, vib_depth, vib_speed, sr, fx);
        let data = if stereo_width <= 0.0 {
            self.make_data_mono(&left, volume, sr)
        } else {
            let w = stereo_width.min(1.0);
            let right = if wf == "noise" {
                build_sfx_buffer(&wf, base_freq, slide, n, na, nd, vib_depth, vib_speed, sr, fx)
            } else {
                let detune = 1.0 + 0.04 * w;
                build_sfx_buffer(&wf, base_freq * detune, slide * detune, n, na, nd, vib_depth, vib_speed, sr, fx)
            };
            self.make_data_stereo(&left, &right, volume, sr)
        };
        Ok(self.push_slot(data, 1.0))
    }

    /// Signierte Spitzenwerte zum Zeichnen einer Wellenform.
    ///
    /// Liefert `anzahl` Werte in -1..1: je Abschnitt das Sample mit dem
    /// GROESSTEN Betrag, mit seinem Vorzeichen. Der blosse Mittelwert waere
    /// dafuer unbrauchbar -- bei einem Ton mit 44100 Werten auf 600 Punkte
    /// mittelte er sich gegen null, und die Anzeige zeigte einen Strich.
    ///
    /// Am SOUND-Handle statt an AUDIO_SFX: damit zeichnet dieselbe Routine
    /// auch einen geladenen Klang oder einen Ton aus AUDIO_TONE.
    pub fn sound_wave(&self, idx: i64, anzahl: i64) -> Result<Vec<f64>, String> {
        if anzahl < 1 || anzahl > 100_000 {
            return Err("AUDIO_SOUND_WAVE: anzahl muss zwischen 1 und 100000 liegen".into());
        }
        let slot = self.slot(idx, "AUDIO_SOUND_WAVE")?;
        let data = slot.data.as_ref()
            .ok_or_else(|| crate::handle::frei_meldung("AUDIO_SOUND_WAVE", "SOUND", idx, "SOUND_FREE"))?;
        let frames = &data.frames;
        let n = frames.len();
        if n == 0 { return Ok(vec![0.0; anzahl as usize]); }
        let anzahl = anzahl as usize;
        let mut out = Vec::with_capacity(anzahl);
        for i in 0..anzahl {
            let von = i * n / anzahl;
            // Mindestens EIN Sample je Abschnitt: bei anzahl > n waeren die
            // Grenzen sonst gleich und der Abschnitt leer.
            let bis = (((i + 1) * n / anzahl).max(von + 1)).min(n);
            let mut best = 0.0f32;
            for f in &frames[von..bis] {
                if f.left.abs() > best.abs() { best = f.left; }
            }
            out.push(best as f64);
        }
        Ok(out)
    }

    /// Einen Klang als WAV-Datei sichern (`bits` = 16 signed, Vorgabe, oder
    /// 8 unsigned -- so schreibt es die WAV-Spezifikation vor, 8 Bit ist
    /// vorzeichenlos und 16 Bit vorzeichenbehaftet).
    ///
    /// Geschrieben werden die Frames, WIE SIE SIND. Die Lautstaerke aus
    /// AUDIO_SFX steckt bereits darin (`make_data_mono` rechnet sie ein);
    /// `slot.vol` obendrauf waere sie ein zweites Mal -- gemessen: eine
    /// Lautstaerke 0.7 landete als 0.49 in der Datei. `slot.vol` ist ausserdem
    /// die ABSPIEL-Lautstaerke des letzten AUDIO_PLAY, also nichts, was eine
    /// gespeicherte Datei erben sollte.
    pub fn save_wav(&self, idx: i64, pfad: &str, bits: i64) -> Result<(), String> {
        if bits != 8 && bits != 16 {
            return Err("AUDIO_SAVE_WAV: bits muss 8 oder 16 sein".into());
        }
        let slot = self.slot(idx, "AUDIO_SAVE_WAV")?;
        let data = slot.data.as_ref()
            .ok_or_else(|| crate::handle::frei_meldung("AUDIO_SAVE_WAV", "SOUND", idx, "SOUND_FREE"))?;
        let sr = data.sample_rate;
        // Stereo nur, wenn die Kanaele sich unterscheiden -- AUDIO_TONE & Co.
        // legen denselben Wert auf beide, und eine doppelt so grosse Datei
        // ohne Gegenwert waere eine Ueberraschung.
        let stereo = data.frames.iter().any(|f| (f.left - f.right).abs() > 1e-6);
        let werte: Vec<f32> = if stereo {
            data.frames.iter().flat_map(|f| [f.left, f.right]).collect()
        } else {
            data.frames.iter().map(|f| f.left).collect()
        };
        let buf = crate::wav::bytes(if stereo { 2 } else { 1 }, sr, bits as u16, &werte);
        std::fs::write(pfad, &buf)
            .map_err(|e| format!("AUDIO_SAVE_WAV: '{}' liess sich nicht schreiben -- {}", pfad, e))
    }

    // ================= Sampler (SAMPLE_*) =================
    pub fn sample_load(&mut self, path: &str) -> Result<i64, String> {
        let resolved = crate::builtins::resolve_asset_path(path);
        crate::builtins::datei_da(&resolved, "SAMPLE_LOAD")?;
        // Kira dekodiert die Datei; wir lesen die Frames als mono f32.
        let data = static_von_pfad(&resolved)
            .map_err(|e| format!("SAMPLE_LOAD: {}", e))?;
        let sr = data.sample_rate;
        let mono: Vec<f32> = data.frames.iter().map(|f| (f.left + f.right) * 0.5).collect();
        if mono.is_empty() { return Err("SAMPLE_LOAD: Sample ist leer".into()); }
        self.samples.push(Sample { data: mono, sr, loop_start: 0, loop_end: 0,
                                   loop_mode: LoopArt::Vorwaerts });
        self.sample_frei.push(false);
        Ok((self.samples.len() - 1) as i64)
    }

    /// SAMPLE_FROM_BUFFER(puffer, abtastrate) -- ein Sample aus rohem
    /// 16-Bit-PCM (vorzeichenbehaftet, little endian, mono). So liegen die
    /// Samples im Tracker-Format (Base64 in der JSON) -- mit
    /// BUFFER_FROM_BASE64 davor wird daraus ohne Umweg ueber eine Datei ein
    /// spielbares Instrument.
    pub fn sample_from_pcm16(&mut self, bytes: &[u8], sr: i64) -> Result<i64, String> {
        if !(1000..=384_000).contains(&sr) {
            return Err("SAMPLE_FROM_BUFFER: abtastrate muss 1000..384000 sein".into());
        }
        if bytes.is_empty() { return Err("SAMPLE_FROM_BUFFER: der Puffer ist leer".into()); }
        if bytes.len() % 2 != 0 {
            return Err(format!(
                "SAMPLE_FROM_BUFFER: ungerade Laenge {} -- 16-Bit-PCM hat zwei Bytes je Wert", bytes.len()));
        }
        let data = pcm16_zu_float(bytes);
        self.samples.push(Sample { data, sr: sr as u32, loop_start: 0, loop_end: 0,
                                   loop_mode: LoopArt::Vorwaerts });
        self.sample_frei.push(false);
        Ok((self.samples.len() - 1) as i64)
    }

    /// SAMPLE_FROM_SOUND(sound) -- ein SOUND (aus SPEAK_SOUND, AUDIO_NOTE,
    /// LOADSOUND ...) als Sample, Kanaele wie bei SAMPLE_LOAD gemittelt,
    /// Abtastrate uebernommen. Vorher ging das nur ueber AUDIO_SAVE_WAV +
    /// SAMPLE_LOAD, also ueber eine Zwischendatei und 16 Bit.
    pub fn sample_from_sound(&mut self, idx: i64) -> Result<i64, String> {
        let slot = self.slot(idx, "SAMPLE_FROM_SOUND")?;
        let data = slot.data.as_ref()
            .ok_or_else(|| crate::handle::frei_meldung("SAMPLE_FROM_SOUND", "SOUND", idx, "SOUND_FREE"))?;
        let sr = data.sample_rate;
        let mono: Vec<f32> = data.frames.iter().map(|f| (f.left + f.right) * 0.5).collect();
        if mono.is_empty() { return Err("SAMPLE_FROM_SOUND: der Klang ist leer".into()); }
        self.samples.push(Sample { data: mono, sr, loop_start: 0, loop_end: 0,
                                   loop_mode: LoopArt::Vorwaerts });
        self.sample_frei.push(false);
        Ok((self.samples.len() - 1) as i64)
    }

    /// Die Handle-Regel fuer Samples (CLAUDE.md, Handles).
    fn sample_griff(&self, idx: i64, fn_: &str) -> Result<usize, String> {
        crate::handle::griff_merker(fn_, "SAMPLE", "SAMPLE_FREE", idx, &self.sample_frei)
    }

    /// SAMPLE_FREE: die Daten freigeben -- samt den Klaengen, die
    /// SAMPLE_PLAY fuer jede Tonhoehe selbst angelegt hat (bis 2026.54 blieben
    /// sie liegen, ein Leck in langen Programmen, Bericht 3, D8). Still, auch
    /// doppelt. Der Besitzer nimmt mit wie gui und ATLAS: was noch klingt,
    /// verstummt, und ein Setzer auf einem dieser Klaenge nennt SAMPLE_FREE.
    pub fn sample_free(&mut self, idx: i64) -> Result<(), String> {
        if idx >= 0 && (idx as usize) < self.sample_frei.len() && self.sample_frei[idx as usize] { return Ok(()); }
        let i = self.sample_griff(idx, "SAMPLE_FREE")?;
        self.sample_frei[i] = true;
        self.samples[i].data = Vec::new();
        let eigene: Vec<i64> = self.sample_cache.iter().filter(|(k, _)| k.0 == i).map(|(_, &v)| v).collect();
        self.sample_cache.retain(|k, _| k.0 != i);
        for snd in eigene {
            if let Some(s) = self.sounds.get_mut(snd as usize) {
                for h in s.alle() { h.stop(tween_now()); }
                // Gestoppt und losgelassen: AUDIO_IS_PLAYING fragt die Griffe,
                // und ein gestoppter Griff meldet sich erst nach dem naechsten
                // Takt des Mischers als still.
                s.handle = None;
                s.geplant.clear();
                s.data = None;
                s.schleife = None;
                s.frei_von = Some("SAMPLE_FREE");
            }
        }
        Ok(())
    }

    pub fn sample_set_loop(&mut self, idx: i64, start: i64, end: i64,
                           art: Option<&str>, fn_: &str) -> Result<(), String> {
        let modus = match art { Some(a) => Some(LoopArt::parse(a, fn_)?), None => None };
        let i = self.sample_griff(idx, fn_)?;
        let s = &mut self.samples[i];
        let n = s.data.len();
        let start = start.max(0) as usize;
        let end = (end.max(0) as usize).min(n);
        if end <= start { return Err(format!("{}: end muss > start sein", fn_)); }
        s.loop_start = start; s.loop_end = end;
        s.loop_mode = modus.unwrap_or(LoopArt::Vorwaerts);
        self.sample_cache.retain(|k, _| k.0 != idx as usize);
        Ok(())
    }

    /// SAMPLE_NOTE(sample, halbtoene, dauer_ms, attack, decay, sustain,
    /// release, vol[, slide_halbtoene]) -> SOUND. Das Gegenstueck zu
    /// AUDIO_NOTE fuer ein Sample: dieselbe Huellkurve (Release haengt
    /// HINTEN an, Laenge = dauer + release), die Loop-Region haelt den Ton,
    /// solange er klingen soll. Anders als SAMPLE_PLAY spielt es nichts ab
    /// -- es liefert einen Klang, den man planen (AUDIO_PLAY_AT) oder
    /// mischen (AUDIO_SOUND_MIX) kann; genau das braucht ein Tracker.
    #[allow(clippy::too_many_arguments)]
    pub fn sample_note(&mut self, sidx: i64, halbtoene: f64, dauer_ms: i64,
                       attack_ms: i64, decay_ms: i64, sustain: f64, release_ms: i64,
                       volume: f64, slide_halbtoene: f64) -> Result<i64, String> {
        lautstaerke(volume, "SAMPLE_NOTE")?;
        let i = self.sample_griff(sidx, "SAMPLE_NOTE")?;
        let s = &self.samples[i];
        if !(-120.0..=120.0).contains(&halbtoene) || !halbtoene.is_finite() {
            return Err("SAMPLE_NOTE: halbtoene muss -120..120 sein".into());
        }
        if !(1..=600_000).contains(&dauer_ms) {
            return Err("SAMPLE_NOTE: duration_ms muss 1..600000 sein".into());
        }
        if attack_ms < 0 || decay_ms < 0 || release_ms < 0 {
            return Err("SAMPLE_NOTE: attack/decay/release muessen >= 0 sein".into());
        }
        if release_ms > 60_000 {
            return Err("SAMPLE_NOTE: release_ms muss <= 60000 sein".into());
        }
        if !(-120.0..=120.0).contains(&slide_halbtoene) || !slide_halbtoene.is_finite() {
            return Err("SAMPLE_NOTE: slide_halbtoene muss -120..120 sein".into());
        }
        let sr: u32 = 44100;
        let n_hold = ((sr as f64 * dauer_ms as f64 / 1000.0) as usize).max(1);
        let nr = (sr as f64 * release_ms as f64 / 1000.0) as usize;
        let schritt = s.sr as f64 / sr as f64 * 2f64.powf(halbtoene / 12.0);
        let schleife = if s.loop_end > s.loop_start {
            Some((s.loop_start, s.loop_end, s.loop_mode))
        } else { None };
        let mut buf = sample_stimme(&s.data, schritt, n_hold, n_hold + nr, slide_halbtoene, schleife);
        huellkurve(&mut buf, n_hold, attack_ms, decay_ms, sustain, sr);
        let data = self.make_data_mono(&buf, volume, sr);
        Ok(self.push_slot(data, 1.0))
    }

    /// Abtastrate eines Samples (Frames je Sekunde) -- fuer die Befehle, die
    /// Zeit statt Frames nehmen (SAMPLE_SET_LOOP_TIME).
    pub fn sample_rate(&self, idx: i64, fn_: &str) -> Result<f64, String> {
        let i = self.sample_griff(idx, fn_)?;
        Ok(self.samples[i].sr as f64)
    }
    /// AUDIO_SOUND_DURATION(s): die Laenge eines Klangs in Sekunden (wie
    /// SAMPLE_DURATION). Bis 2026.54 gab es keine Abfrage (Bericht 2, B5).
    pub fn sound_dauer_s(&self, idx: i64) -> Result<f64, String> {
        let d = self.slot(idx, "AUDIO_SOUND_DURATION")?.data.as_ref()
            .ok_or_else(|| crate::handle::frei_meldung("AUDIO_SOUND_DURATION", "SOUND", idx, "SOUND_FREE"))?;
        Ok(d.frames.len() as f64 / d.sample_rate.max(1) as f64)
    }

    pub fn sample_len(&self, idx: i64) -> Result<f64, String> {
        let i = self.sample_griff(idx, "SAMPLE_LEN")?;
        let s = &self.samples[i];
        Ok(s.data.len() as f64 / s.sr as f64)
    }

    pub fn sample_play(&mut self, sidx: i64, semitones: f64, volume: f64,
                       dur_ms: i64) -> Result<i64, String> {
        lautstaerke(volume, "SAMPLE_PLAY")?;
        let si = self.sample_griff(sidx, "SAMPLE_PLAY")?;
        let ratio = 2f64.powf(semitones / 12.0);
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err("SAMPLE_PLAY: ungueltige Tonhoehe".into());
        }
        let v = volume.clamp(0.0, 1.0);
        let key = (si, (semitones * 100.0).round() as i64, dur_ms);
        if let Some(&snd) = self.sample_cache.get(&key) {
            return self.start_slot(snd, "SAMPLE_PLAY", v, 0, 0, FadeCurve::Linear).map(|_| snd);
        }
        let sr = self.samples[si].sr;
        let s = &self.samples[si];
        let buf = resample(&s.data, s.sr, ratio, dur_ms, s.loop_start, s.loop_end, s.loop_mode);
        if buf.is_empty() { return Err("SAMPLE_PLAY: leeres Sample".into()); }
        // Volume nicht in den Cache backen -> bei vol=1.0 bauen, per Slot setzen.
        let data = self.make_data_mono(&buf, 1.0, sr);
        let snd = self.push_slot(data, 1.0);
        self.sample_cache.insert(key, snd);
        self.start_slot(snd, "SAMPLE_PLAY", v, 0, 0, FadeCurve::Linear)?;
        Ok(snd)
    }

    // ================= Channel-Steuerung (AUDIO_*) =================
    pub fn ch_play(&mut self, idx: i64, loops: i64, volume: f64, fade_in_ms: i64,
                   easing: &str) -> Result<i64, String> {
        let curve = FadeCurve::parse(easing, "AUDIO_PLAY")?;
        self.start_slot(idx, "AUDIO_PLAY", volume, loops, fade_in_ms, curve)?;
        Ok(idx)
    }
    pub fn ch_pause(&mut self, idx: i64) -> Result<(), String> {
        for h in self.slot_mut(idx, "AUDIO_PAUSE")?.alle() { h.pause(tween_now()); }
        Ok(())
    }
    pub fn ch_resume(&mut self, idx: i64) -> Result<(), String> {
        for h in self.slot_mut(idx, "AUDIO_RESUME")?.alle() { h.resume(tween_now()); }
        Ok(())
    }
    pub fn ch_stop(&mut self, idx: i64, fade_out_ms: i64, easing: &str) -> Result<(), String> {
        let curve = FadeCurve::parse(easing, "AUDIO_STOP")?;
        let s = self.slot_mut(idx, "AUDIO_STOP")?;
        s.loops = 0;
        for h in s.alle() {
            h.stop(if fade_out_ms > 0 { tween_ms_eased(fade_out_ms, curve) } else { tween_now() });
        }
        Ok(())
    }
    pub fn ch_is_playing(&self, idx: i64) -> Result<bool, String> {
        let s = self.slot(idx, "AUDIO_IS_PLAYING")?;
        Ok(s.instanzen().any(|(h, st)| self.instanz_zustand(h, st) == 1))
    }
    /// AUDIO_IS_WAITING(sound) -- mit AUDIO_PLAY_AT geplant, aber die Uhr hat
    /// den Tick noch nicht erreicht.
    pub fn ch_is_waiting(&self, idx: i64) -> Result<bool, String> {
        let s = self.slot(idx, "AUDIO_IS_WAITING")?;
        Ok(s.instanzen().any(|(h, st)| self.instanz_zustand(h, st) == 2))
    }
    /// 0 = still, 1 = klingt, 2 = wartet auf seinen Tick. Eine Uhr, die es
    /// nicht mehr gibt, startet den Klang nie -- er gilt dann als still.
    fn instanz_zustand(&self, h: &StaticSoundHandle, start: &Option<(i64, u64)>) -> u8 {
        if h.state() != PlaybackState::Playing { return 0; }
        match start {
            None => 1,
            Some((c, t)) => match self.clocks.get(*c as usize).and_then(|x| x.as_ref()) {
                None => 0,
                Some(cs) => if cs.handle.time().ticks >= *t { 1 } else { 2 },
            },
        }
    }
    pub fn ch_set_volume(&mut self, idx: i64, v: f64) -> Result<(), String> {
        let vol = lautstaerke(v, "AUDIO_VOLUME")?;
        let s = self.lebt_mut(idx, "AUDIO_VOLUME")?;
        s.vol = vol as f32;
        for h in s.alle() { h.set_volume(db(vol), tween_now()); }
        Ok(())
    }
    pub fn ch_get_volume(&self, idx: i64) -> Result<f64, String> {
        Ok(self.slot(idx, "AUDIO_GET_VOLUME")?.vol as f64)
    }
    /// AUDIO_GET_PAN(ch) -- wo die zuletzt gestartete Instanz steht, 0..1;
    /// waehrend AUTOPAN oder einer Wanderung die Lage in diesem Augenblick.
    pub fn ch_get_pan(&self, idx: i64) -> Result<f64, String> {
        let s = self.slot(idx, "AUDIO_GET_PAN")?;
        Ok(match &s.pan_anim {
            Some(p) => pendulum_pos(p.start.elapsed().as_secs_f64(), p.period_s, p.depth),
            None => s.pan.jetzt(),
        })
    }
    /// AUDIO_PITCH(ch, faktor) -- Abspielgeschwindigkeit/Tonhoehe (1.0 normal,
    /// 2.0 Oktave hoeher, 0.5 tiefer). Kira braucht &mut auf dem Handle; die VM
    /// ruft ueber audio_mut() (=&mut Audio), daher ist die Signatur &mut self.
    pub fn ch_pitch(&mut self, idx: i64, factor: f64) -> Result<(), String> {
        for h in self.lebt_mut(idx, "AUDIO_PITCH")?.alle() {
            h.set_playback_rate(factor, tween_now());
        }
        Ok(())
    }
    pub fn ch_pan(&mut self, idx: i64, left: f64, right: f64) -> Result<(), String> {
        let l = lautstaerke(left, "AUDIO_PAN")?;
        let r = lautstaerke(right, "AUDIO_PAN")?;
        let vol = l.max(r);
        let pos = if l + r > 0.0 { r / (l + r) } else { 0.5 };  // 0=links,1=rechts
        let s = self.lebt_mut(idx, "AUDIO_PAN")?;
        s.vol = vol as f32;
        s.pan_anim = None;
        s.pan = PanLage::Fest(pos);
        for h in s.alle() {
            h.set_volume(db(vol), tween_now());
            h.set_panning(pan_of(pos), tween_now());
        }
        Ok(())
    }
    pub fn ch_pan_pos(&mut self, idx: i64, p: f64, fn_: &str) -> Result<(), String> {
        let s = self.lebt_mut(idx, fn_)?;
        s.pan_anim = None;
        s.pan = PanLage::Fest(p.clamp(0.0, 1.0));
        for h in s.alle() { h.set_panning(pan_of(p), tween_now()); }
        Ok(())
    }
    pub fn ch_pan_slide(&mut self, idx: i64, from: f64, to: f64, dur_ms: i64,
                        easing: &str, fn_: &str) -> Result<(), String> {
        let curve = FadeCurve::parse(easing, fn_)?;
        let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
        let s = self.lebt_mut(idx, "AUDIO_PAN_SLIDE")?;
        s.pan_anim = None;
        s.pan = PanLage::Gleiten { von: from, nach: to, start: std::time::Instant::now(), ms: dur_ms, kurve: curve };
        for h in s.alle() {
            h.set_panning(pan_of(from), tween_now());                    // Startpunkt
            h.set_panning(pan_of(to), tween_ms_eased(dur_ms, curve));    // Kira tweent nativ
        }
        Ok(())
    }
    pub fn ch_autopan(&mut self, idx: i64, period_s: f64, depth: f64, fn_: &str) -> Result<(), String> {
        // Einschalten ist Setzen (Fehler nach SOUND_FREE), Ausschalten (0) still.
        let s = if period_s > 0.0 { self.lebt_mut(idx, fn_)? } else { self.slot_mut(idx, fn_)? };
        // Ausschalten laesst den Klang, wo das Pendel gerade war.
        if let Some(p) = &s.pan_anim {
            s.pan = PanLage::Fest(pendulum_pos(p.start.elapsed().as_secs_f64(), p.period_s, p.depth));
        }
        s.pan_anim = if period_s <= 0.0 { None } else {
            Some(Pendulum { period_s, depth: depth.clamp(0.0, 1.0), start: std::time::Instant::now() })
        };
        Ok(())
    }

    pub fn pause_all(&mut self) {
        for s in &mut self.sounds { for h in s.alle() { h.pause(tween_now()); } }
    }
    pub fn resume_all(&mut self) {
        for s in &mut self.sounds { for h in s.alle() { h.resume(tween_now()); } }
    }
    pub fn stop_all(&mut self) {
        for s in &mut self.sounds {
            s.loops = 0; s.pan_anim = None;
            if let Some(h) = s.handle.as_mut() { h.stop(tween_now()); }
            s.weitere_stoppen();
        }
    }
    pub fn set_num_channels(&mut self, n: i64) { self.num_channels = n.max(0); }
    pub fn get_num_channels(&self) -> i64 { self.num_channels }
    /// AUDIO_VOICE_COUNT(sound): wie viele Stimmen dieses Klangs gerade
    /// klingen (AUDIO_PLAY_VOICE und AUDIO_PLAY_AT legen weitere an).
    pub fn voice_count(&self, idx: i64) -> Result<i64, String> {
        let s = self.slot(idx, "AUDIO_VOICE_COUNT")?;
        Ok(s.instanzen().filter(|(h, st)| self.instanz_zustand(h, st) == 1).count() as i64)
    }
    pub fn busy_channels(&self) -> i64 {
        self.sounds.iter().filter(|s| s.instanzen().any(|(h, st)| self.instanz_zustand(h, st) == 1)).count() as i64
    }

    // ================= Musik =================
    // Stream-Formate (ogg/mp3/wav/flac) streamen von Platte; Tracker-Module
    // (.mod/.xm/.s3m/.it) werden beim Laden EINMAL zu PCM gerendert (ein
    // Loop-Durchlauf) und im RAM via loop_region nahtlos geloopt -> volle
    // Steuerung (Volume/Pitch/Pause/Position) gratis ueber den Sound-Handle.

    pub fn music_load(&mut self, path: &str) -> Result<(), String> {
        let resolved = crate::builtins::resolve_asset_path(path);
        crate::builtins::datei_da(&resolved, "AUDIO_MUSIC_LOAD")?;
        let source = if is_module_path(&resolved) {
            let bytes = std::fs::read(&resolved)
                .map_err(|e| format!("AUDIO_MUSIC_LOAD: {}", e))?;
            // Einmal parsen, um Fehler frueh zu melden; gespielt wird aus den Bytes.
            Module::load(&bytes).map_err(|e| format!("AUDIO_MUSIC_LOAD: {}", kira_text(&e)))?;
            MusicSource::Module(bytes)
        } else {
            // Testweise oeffnen, um Fehler frueh zu melden.
            #[cfg(not(target_arch = "wasm32"))]
            musik_strom(&resolved).map_err(|e| format!("AUDIO_MUSIC_LOAD: {}", kira_text(&e)))?;
            #[cfg(target_arch = "wasm32")]
            static_von_pfad(&resolved).map_err(|e| format!("AUDIO_MUSIC_LOAD: {}", e))?;
            MusicSource::Stream(resolved)
        };
        if let Some(h) = self.music_handle.as_mut() { mh_stop(h, tween_now()); }
        self.music_handle = None;
        self.music_source = Some(source);
        self.music_queue = None;
        self.music_loops = -1;
        self.music_paused = false;
        Ok(())
    }

    fn start_music(&mut self, vol: f32, loops: i64, fade_in_ms: i64, curve: FadeCurve) -> Result<(), String> {
        if let Some(h) = self.music_handle.as_mut() { mh_stop(h, tween_now()); }
        let vol_db = if fade_in_ms > 0 { Decibels::SILENCE } else { db(vol as f64) };
        let pitch = self.music_pitch as f64;
        let endless = loops < 0;
        let mut handle = match self.music_source.as_ref() {
            None => return Ok(()),
            #[cfg(not(target_arch = "wasm32"))]
            Some(MusicSource::Stream(path)) => {
                let mut data = musik_strom(path)
                    .map_err(|e| format!("AUDIO_MUSIC_PLAY: {}", kira_text(&e)))?;
                if endless { data = data.loop_region(0.0..); }
                data = data.volume(vol_db).playback_rate(pitch);
                MusicHandle::Stream(self.music_track.play(data)   // Musik-Bus
                    .map_err(|e| format!("AUDIO_MUSIC_PLAY: {}", kira_text(&e)))?)
            }
            // Web: kein Streaming -> das Stueck einmal ganz laden. Fuer die
            // ueblichen Groessen (ein paar hundert KB) ist das unauffaellig.
            #[cfg(target_arch = "wasm32")]
            Some(MusicSource::Stream(path)) => {
                let mut data = static_von_pfad(path)
                    .map_err(|e| format!("AUDIO_MUSIC_PLAY: {}", e))?;
                if endless { data = data.loop_region(0.0..); }
                data = data.volume(vol_db).playback_rate(pitch);
                MusicHandle::Static(self.music_track.play(data)
                    .map_err(|e| format!("AUDIO_MUSIC_PLAY: {}", kira_text(&e)))?)
            }
            Some(MusicSource::Module(bytes)) => {
                // Modul frisch parsen + leaken -> 'static-Borrow fuer den
                // Player; der ModuleSound gibt das Modul im Drop frei.
                let module = Module::load(bytes)
                    .map_err(|e| format!("AUDIO_MUSIC_PLAY: {}", kira_text(&e)))?;
                let module_ptr = Box::into_raw(Box::new(module));
                let loop_max = if endless { 0 } else { (loops as usize) + 1 };
                // Fade-in: bei 0 starten und im Sound hochrampen.
                let shared = ModShared::new(if fade_in_ms > 0 { 0.0 } else { vol }, self.music_pitch);
                if fade_in_ms > 0 {
                    shared.fade_ms.store(fade_in_ms as u32, Relaxed);
                    shared.fade_curve.store(curve.as_u8(), Relaxed);
                    shared.vol_target.store(vol.to_bits(), Relaxed);
                }
                let data = ModuleSoundData { module_ptr, loop_max, shared };
                MusicHandle::Module(self.music_track.play(data)   // Musik-Bus
                    .map_err(|_| "AUDIO_MUSIC_PLAY: Modul konnte nicht gestartet werden".to_string())?)
            }
        };
        // Fade-in fuer Stream/Static (Module macht es selbst, s.o.).
        if fade_in_ms > 0 && !matches!(handle, MusicHandle::Module(_)) {
            mh_set_volume(&mut handle, db(vol as f64), tween_ms_eased(fade_in_ms, curve));
        }
        self.music_handle = Some(handle);
        self.music_loops = if endless { -1 } else { loops };
        self.music_paused = false;
        Ok(())
    }

    pub fn play_music(&mut self, path: &str, loops: i64, volume: f64) -> Result<(), String> {
        self.music_vol = lautstaerke(volume, "PLAYMUSIC")? as f32;
        self.music_load(path)?;
        self.start_music(self.music_vol, loops, 0, FadeCurve::Linear)
    }
    pub fn stop_music(&mut self) {
        if let Some(h) = self.music_handle.as_mut() { mh_stop(h, tween_now()); }
        self.music_handle = None;
    }
    pub fn music_play(&mut self, loops: i64, fade_in_ms: i64, easing: &str) -> Result<(), String> {
        let curve = FadeCurve::parse(easing, "AUDIO_MUSIC_PLAY")?;
        let v = self.music_vol;
        self.start_music(v, loops, fade_in_ms, curve)
    }
    pub fn music_stop(&mut self, fade_out_ms: i64, easing: &str) -> Result<(), String> {
        let curve = FadeCurve::parse(easing, "AUDIO_MUSIC_STOP")?;
        // Review-Fund: `ch_stop` (normale Kanaele) setzt `loops = 0` VOR dem
        // eigentlichen Stop -- music_stop tat das nie. `update()` sieht einen
        // Fade-Stop als normales "Ende erreicht" (music_ended), und mit noch
        // positivem `music_loops` (endliche Wiederholungen) startete der Song
        // einen Frame nach dem beabsichtigten Fade-Out wieder von vorne, auf
        // voller Lautstaerke. Endlos-Loops (-1) und Tracker-Module waren
        // unbetroffen (music_loops bleibt -1 bzw. `is_module`-Gate greift).
        self.music_loops = 0;
        match self.music_handle.as_mut() {
            Some(MusicHandle::Module(a)) if fade_out_ms > 0 => {
                // Ausfaden auf 0 und am Ende beenden (Sound raeumt sich selbst).
                a.fade_ms.store(fade_out_ms as u32, Relaxed);
                a.fade_curve.store(curve.as_u8(), Relaxed);
                a.finish_at_zero.store(true, Relaxed);
                a.vol_target.store(0.0f32.to_bits(), Relaxed);
            }
            Some(h) => mh_stop(h, if fade_out_ms > 0 { tween_ms_eased(fade_out_ms, curve) } else { tween_now() }),
            None => {}
        }
        if fade_out_ms <= 0 { self.music_handle = None; }
        Ok(())
    }
    pub fn music_pause(&mut self) {
        if let Some(h) = self.music_handle.as_mut() { mh_pause(h, tween_now()); self.music_paused = true; }
    }
    pub fn music_resume(&mut self) {
        if let Some(h) = self.music_handle.as_mut() { mh_resume(h, tween_now()); self.music_paused = false; }
    }
    pub fn music_set_volume(&mut self, v: f64) -> Result<(), String> {
        self.music_vol = lautstaerke(v, "AUDIO_MUSIC_VOLUME")? as f32;
        let d = db(self.music_vol as f64);
        if let Some(h) = self.music_handle.as_mut() { mh_set_volume(h, d, tween_now()); }
        Ok(())
    }
    pub fn music_get_volume(&self) -> f64 { self.music_vol as f64 }
    pub fn music_set_pitch(&mut self, factor: f64) {
        // Review-Fund: nur nach unten geklemmt -- ein absurd hoher Faktor
        // (z.B. AUDIO_MUSIC_PITCH 1000000) laesst ModuleSound::process
        // (`self.frac += pitch; while self.frac >= 1.0 { pull(); }`) pro
        // Ausgabe-Sample ~pitch-mal den Tracker-Player aufrufen -- auf dem
        // ECHTZEIT-Audio-Thread, also Dropouts/Freeze statt nur einer
        // Verzerrung. 64x Geschwindigkeit ist bereits weit jenseits jedes
        // musikalischen Sinns, deckelt aber die Worst-Case-Arbeit pro Sample.
        self.music_pitch = factor.clamp(0.0, 64.0) as f32;
        let r = self.music_pitch as f64;
        if let Some(h) = self.music_handle.as_mut() { mh_set_rate(h, r, tween_now()); }
    }
    pub fn music_get_pitch(&self) -> f64 { self.music_pitch as f64 }
    pub fn music_position(&self) -> f64 {
        match self.music_handle.as_ref() {
            #[cfg(not(target_arch = "wasm32"))]
            Some(MusicHandle::Stream(h)) => h.position(),
            Some(MusicHandle::Static(h)) => h.position(),
            Some(MusicHandle::Module(a)) => {
                let sr = a.sr.load(Relaxed).max(1) as f64;
                a.pos_frames.load(Relaxed) as f64 / sr
            }
            None => 0.0,
        }
    }
    /// Musik an eine Stelle setzen (Sekunden ab Anfang) -- das Gegenstueck zu
    /// `music_position`, das es bis jetzt nur zum Lesen gab.
    ///
    /// Drei Entscheidungen, die nicht selbsterklaerend sind:
    ///
    /// **Ohne laufende Musik ein FEHLER**, waehrend `music_pause`/`_resume`
    /// dort stillschweigend nichts tun. Der Unterschied ist die verlorene
    /// Absicht: eine Pause auf Nichts hat kein Ziel, ein Sprung schon. Der
    /// naheliegende Anfaengerfehler ist
    ///     AUDIO_MUSIC_LOAD("x.ogg") : AUDIO_MUSIC_SEEK(30.0) : AUDIO_MUSIC_PLAY()
    /// -- den Griff gibt es erst ab PLAY, der Sprung fiele also lautlos unter
    /// den Tisch und das Stueck begaenne bei 0.
    ///
    /// **MOD/XM koennen es nicht.** Ihre Zeitachse sind Pattern, Zeilen und
    /// Ticks; wie viele SEKUNDEN bis dorthin vergehen, haengt an Tempo- und
    /// Geschwindigkeitswechseln mitten im Stueck und liesse sich nur durch
    /// Vorspielen ermitteln. (`xmrsplayer` hat `goto(pattern, zeile, speed)`
    /// -- das waere ein eigener Befehl in Tracker-Einheiten, kein SEEK.)
    /// `AUDIO_MUSIC_POSITION` liefert fuer Module trotzdem Sekunden: Mitzaehlen
    /// kann man sie, Anspringen nicht.
    ///
    /// **Hinter dem Ende** wird nicht geprueft -- die Laenge eines Streams
    /// kennt Kira selbst nicht, ohne ihn zu lesen. Der Sound endet dann
    /// einfach (bzw. springt bei Endlos-Wiederholung an den Anfang).
    /// (Dass `sekunden >= 0` ist, prueft der Wrapper in vm.rs -- dort laeuft
    /// die Pruefung VOR der Audio-Initialisierung und ist damit auch auf einer
    /// Maschine ohne Soundkarte als Golden-Test nachweisbar.)
    pub fn music_seek(&mut self, sekunden: f64) -> Result<(), String> {
        match self.music_handle.as_mut() {
            #[cfg(not(target_arch = "wasm32"))]
            Some(MusicHandle::Stream(h)) => { h.seek_to(sekunden); Ok(()) }
            Some(MusicHandle::Static(h)) => { h.seek_to(sekunden); Ok(()) }
            Some(MusicHandle::Module(_)) => Err(
                "AUDIO_MUSIC_SEEK: MOD-/XM-Musik laesst sich nicht auf eine Sekunde \
                 setzen (ihre Zeitachse sind Pattern und Zeilen)".into()),
            None => Err(
                "AUDIO_MUSIC_SEEK: es laeuft keine Musik -- erst AUDIO_MUSIC_PLAY()".into()),
        }
    }
    pub fn music_busy(&self) -> bool {
        matches!(self.music_handle.as_ref().map(mh_state), Some(PlaybackState::Playing))
    }
    /// AUDIO_MUSIC_QUEUE: die Datei muss es geben -- bis 2026.53 merkte
    /// sich die Warteschlange jeden Pfad, und ein vertippter Name fiel erst
    /// am Ende des laufenden Stuecks still unter den Tisch.
    pub fn music_queue(&mut self, path: &str) -> Result<(), String> {
        let gefunden = crate::builtins::resolve_asset_path(path);
        crate::builtins::datei_da(&gefunden, "AUDIO_MUSIC_QUEUE")?;
        self.music_queue = Some(gefunden);
        Ok(())
    }

    /// Web: die Ausgabe-Warteschlange nachfuellen (siehe web_audio.rs).
    ///
    /// Kein Nachrechnen der verstrichenen Zeit noetig -- wir fuellen nur so
    /// weit auf, wie WebAudio leergespielt hat. Das ergibt von selbst Echtzeit.
    #[cfg(target_os = "emscripten")]
    fn web_takt(&mut self) {
        self.manager.backend_mut().nachfuellen();
    }

    // ================= per-Frame-Update (aus FLIP) =================
    pub fn update(&mut self) {
        #[cfg(target_os = "emscripten")]
        self.web_takt();
        // AUTOPAN: Pendel-Position pro Frame schreiben.
        for s in &mut self.sounds {
            if let Some(p) = &s.pan_anim {
                let pos = pendulum_pos(p.start.elapsed().as_secs_f64(), p.period_s, p.depth);
                if let Some(h) = s.handle.as_mut() { h.set_panning(pan_of(pos), tween_now()); }
            }
        }
        // Endliche SFX-Loops: gestoppte Slots mit Restwiederholungen neu starten.
        let n = self.sounds.len();
        for i in 0..n {
            let restart = {
                let s = &self.sounds[i];
                s.loops > 0 && matches!(s.handle.as_ref().map(|h| h.state()), Some(PlaybackState::Stopped))
            };
            if restart {
                // Review-Fund: `start_slot` setzt `pan_anim = None` (richtig
                // fuer einen ECHTEN neuen AUDIO_PLAY-Aufruf) -- dieser interne
                // Neustart fuer eine endliche Wiederholung ist aber dieselbe
                // logische Wiedergabe, kein neuer AUDIO_PLAY. Ohne diese
                // Rettung stoppte AUTOPAN nach der ersten Wiederholung eines
                // Sounds mit `AUDIO_PLAY(ch, 3)` + `AUDIO_AUTOPAN(ch, ...)`.
                // Ebenso die feste Lage und eine laufende Wanderung: bis
                // 2026.59 stand jede Wiederholung wieder in der Mitte, auch
                // nach AUDIO_SET_PAN (AUDIO_GET_PAN haette sonst gelogen).
                let (vol, rem, pan, lage) = { let s = &self.sounds[i]; (s.vol as f64, s.loops - 1, s.pan_anim, s.pan) };
                let _ = self.start_slot(i as i64, "AUDIO_PLAY", vol, 0, 0, FadeCurve::Linear);
                let s = &mut self.sounds[i];
                s.loops = rem;
                s.pan_anim = pan;
                s.pan = lage;
                if pan.is_none() { if let Some(h) = s.handle.as_mut() { lage.anwenden(h); } }
            }
        }
        // Musik: endliche Loops + Queue.
        let music_ended = matches!(self.music_handle.as_ref().map(mh_state), Some(PlaybackState::Stopped))
            && !self.music_paused;
        if music_ended {
            // Module zaehlen ihre Loops selbst (loop_max im Player) -> nicht
            // erneut neu starten; nur Stream/Static brauchen die Restart-Zaehlung.
            let is_module = matches!(self.music_handle.as_ref(), Some(MusicHandle::Module(_)));
            if self.music_loops > 0 && !is_module {
                self.music_loops -= 1;
                let v = self.music_vol;
                let _ = self.start_music(v, 0, 0, FadeCurve::Linear);
            } else if let Some(path) = self.music_queue.take() {
                let v = self.music_vol;
                // Queue-Track laden (Stream oder Modul) und endlos starten.
                if self.music_load(&path).is_ok() { let _ = self.start_music(v, -1, 0, FadeCurve::Linear); }
            }
        }
    }
}

// ======================================================================
// Reine DSP-Helfer: ohne Kira und ohne Geraet, darum mit Rust-Tests pruefbar
// ======================================================================

/// Die Wellenformen der Ton-Befehle: EINE Tafel fuer AUDIO_TONE, AUDIO_NOTE,
/// AUDIO_SFX und AUDIO_LFO_NEW (bis 2026.53 drei Leser: der LFO nahm
/// "sinus" und "puls", die anderen nur Englisch, ohne "pulse"). Eingang
/// zweisprachig, englisch zuerst; geliefert wird der englische Name.
const WELLENFORMEN: &[(&str, &[&str])] = &[
    ("sine", &["sinus"]),
    ("square", &["pulse", "puls", "rechteck"]),
    ("saw", &["sawtooth", "saege", "saegezahn"]),
    ("triangle", &["dreieck"]),
    ("noise", &["rauschen"]),
];

pub(crate) fn wellenform(name: &str, fn_: &str) -> Result<&'static str, String> {
    let n = name.trim().to_lowercase().replace("ä", "ae");
    WELLENFORMEN.iter().find(|(k, alias)| *k == n || alias.contains(&n.as_str())).map(|(k, _)| *k)
        .ok_or_else(|| format!("{}: unbekannte Wellenform '{}' (erlaubt: sine, square/pulse, saw, triangle, noise -- auch sinus, rechteck, saege, dreieck, rauschen)", fn_, name))
}

/// Ein Wert der Wellenform `kind` zur Zeit `t` -- dieselbe Formel wie
/// `phase_value` (bis 2026.53 eine eigene Kopie, Bericht A19), dazu Rauschen.
fn waveform_value(kind: &str, freq: f64, t: f64) -> f64 {
    if kind == "noise" { return rng_uniform(); }
    phase_value(kind, 2.0 * PI64 * freq * t)
}

/// Die Wellenform einer Note, einmal aus dem Text entschieden.
#[derive(Clone, Copy)]
enum Welle { Sinus, Rechteck, Saege, Dreieck, Stumm }

impl Welle {
    /// Der Wert beim Bruchteil `p` einer Schwingung (0..1).
    fn wert(self, p: f64) -> f64 {
        match self {
            Welle::Sinus => (2.0 * PI64 * p).sin(),
            Welle::Rechteck => if p < 0.5 { 1.0 } else { -1.0 },
            Welle::Saege => if p < 0.5 { 2.0 * p } else { 2.0 * p - 2.0 },
            Welle::Dreieck => {
                let sg = if p < 0.5 { 2.0 * p } else { 2.0 * p - 2.0 };
                2.0 * sg.abs() - 1.0
            }
            Welle::Stumm => 0.0,
        }
    }

    fn von(kind: &str) -> Welle {
        match kind {
            "sine" => Welle::Sinus,
            "square" => Welle::Rechteck,
            "saw" => Welle::Saege,
            "triangle" => Welle::Dreieck,
            _ => Welle::Stumm,
        }
    }
}

/// Die Wellenformen an EINER Stelle: `phase` im Bogenmass, beliebig gross.
/// Die Note (`build_note_buffer`) rechnet mit dem Bruchteil `p` (0..1) und
/// einem gedrehten Zeiger fuer den Sinus -- `Welle::wert` ist dieselbe
/// Formel fuer diesen Bruchteil.
fn phase_value(kind: &str, phase: f64) -> f64 {
    match Welle::von(kind) {
        Welle::Sinus => phase.sin(),
        Welle::Rechteck => if phase.sin() >= 0.0 { 1.0 } else { -1.0 },
        w => { let ph = phase / (2.0 * PI64); w.wert(ph - ph.floor()) }
    }
}

/// Rauschen -1..1 aus der Quelle von RND: nach RANDOMIZE(n) klingt es jedes
/// Mal gleich. Bis 2026.54 hatte der Ton einen eigenen, nach der Uhr
/// gesaeten Generator, und ein Ton-Test war nicht wiederholbar (G6).
fn rng_uniform() -> f64 {
    crate::builtins::zufall_0_1() * 2.0 - 1.0
}

/// Parameter der SID-Erweiterungen von AUDIO_SFX (Pulsbreite/PWM + resonanter
/// Tiefpass-Sweep). Defaults reproduzieren exakt den bisherigen Klang.
#[derive(Clone, Copy)]
struct SidFx {
    duty: f64, pwm_depth: f64, pwm_speed: f64,
    flt_cutoff: f64, flt_sweep: f64, flt_res: f64,
}
impl Default for SidFx {
    fn default() -> Self {
        SidFx { duty: 0.5, pwm_depth: 0.0, pwm_speed: 0.0,
                flt_cutoff: 0.0, flt_sweep: 0.0, flt_res: 0.0 }
    }
}

/// Resonanter Tiefpass (Chamberlin SVF) mit ueber die Zeit gleitender
/// Grenzfrequenz -- der SID/Acid-Sweep. Identisch zu `synth.svf_lowpass`
/// (Editor-Vorschau), damit beide gleich klingen. Pure -> Rust-`#[test]`.
///
/// **Stabil nur unterhalb einer Grenze:** der Chamberlin-Filter schaukelt sich
/// auf, sobald `f*f + 2*q*f >= 4` (Eigenwerte ausserhalb des Einheitskreises)
/// -- bei Resonanz 0,25 schon ab etwa einem Viertel der Abtastrate (10,7 kHz
/// bei 44,1 kHz), nicht erst an der Nyquistgrenze. Ein Sweep darueber hinaus
/// (ein langer Blaeserton, dessen Filter sich weiter oeffnet) lief erst in die
/// Begrenzung und dann auf NaN; im Mischer vergiftete das Hall und Kompressor,
/// und der GANZE Ton blieb bis zum Ende stumm (Lichterglanz, Hoerner im Dorf).
/// `f` wird darum knapp unter dieser Grenze gehalten; darunter klingt alles
/// wie zuvor.
fn svf_lowpass(wave: &mut [f64], cutoff: f64, sweep: f64, res: f64, sr: u32) {
    if cutoff <= 0.0 || wave.is_empty() { return; }
    let q = 1.0 - res.clamp(0.0, 0.95);
    let nyq = sr as f64 * 0.5;
    let f_max = 0.95 * ((q * q + 4.0).sqrt() - q);
    let (mut low, mut band) = (0.0f64, 0.0f64);
    for i in 0..wave.len() {
        let fc = (cutoff + sweep * (i as f64 / sr as f64)).clamp(10.0, nyq * 0.99);
        let f = (2.0 * (PI64 * fc / sr as f64).sin()).min(f_max);
        low += f * band;
        let high = wave[i] - low - q * band;
        band += f * high;
        wave[i] = low.clamp(-1.0, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
/// Der Rechenkern von AUDIO_NOTE -- ohne Kira, deshalb fuer sich pruefbar.
///
/// Huellkurve wie im Qt-Tracker (`tracker/instrument.py::_adsr_env`): Attack
/// zuerst geschuetzt, Decay auf den Rest der gehaltenen Zeit geklemmt, der
/// Sustain-Pegel fuellt, was bleibt. Anders als dort haengt das Release
/// HINTEN an: die Laenge ist `dauer + release`.
#[allow(clippy::too_many_arguments)]
fn build_note_buffer(wf: &str, freq: f64, dauer_ms: i64, attack_ms: i64, decay_ms: i64,
                     sustain: f64, release_ms: i64, vib_depth: f64, vib_speed: f64,
                     detune_cents: f64, slide_halbtoene: f64, sr: u32) -> Vec<f64> {
    let srf = sr as f64;
    let n_hold = ((srf * dauer_ms as f64 / 1000.0) as usize).max(1);
    let nr = (srf * release_ms as f64 / 1000.0) as usize;
    let n = n_hold + nr;
    let na = ((srf * attack_ms as f64 / 1000.0) as usize).min(n_hold);
    let nd = ((srf * decay_ms as f64 / 1000.0) as usize).min(n_hold - na);
    let sustain = sustain.clamp(0.0, 1.0);
    let mut buf = vec![0.0f64; n];
    if wf == "noise" {
        for b in buf.iter_mut() { *b = rng_uniform(); }
    } else {
        // Zwei Phasen-Akkumulatoren (Grundton + Detune-Schicht): bei einem
        // Slide aendert sich die Frequenz, und `waveform_value(freq, t)`
        // ohne Akkumulator spraenge dann in der Phase.
        //
        // Tempo (gemessen: 50 Sinusnoten zu 5,5 s brauchten 211 ms mit
        // Vibrato, 102 ohne): die Wellenform wird EINMAL entschieden statt je
        // Wert als Text verglichen; die Phase zaehlt in Umdrehungen (0..1),
        // damit Saege, Dreieck und Rechteck ohne Sinus auskommen; der Sinus
        // ist ein Zeiger, der je Wert um den Schritt weitergedreht und alle
        // NEU_AB Werte exakt neu gesetzt wird (sonst liefe die Rundung davon).
        // Vibrato und Slide laufen ebenso als Zeiger bzw. Faktor weiter.
        // Aendert sich die Frequenz (Vibrato, Slide), wird der Dreh-Schritt
        // alle SCHRITT_AB Werte neu gerechnet -- die Abweichung bleibt unter
        // 1e-4, weit unter allem, was man hoert.
        const NEU_AB: usize = 64;
        const SCHRITT_AB: usize = 8;
        let welle = Welle::von(wf);
        let layers = if detune_cents > 0.0 { 2 } else { 1 };
        let f2 = freq * 2f64.powf(detune_cents / 1200.0);
        let basis = [freq, f2];
        let mut phase = [0.0f64; 2];
        let mut zeiger = [(1.0f64, 0.0f64); 2];   // (cos, sin) der Phase
        let mut dreh = [(1.0f64, 0.0f64); 2];     // (cos, sin) des Schritts
        let ziel = 2f64.powf(slide_halbtoene / 12.0);
        let mit_vib = vib_depth > 0.0 && vib_speed > 0.0;
        let variiert = mit_vib || slide_halbtoene != 0.0;
        let vw = 2.0 * PI64 * vib_speed / srf;
        let (vc, vs) = (vw.cos(), vw.sin());
        let (mut vsin, mut vcos) = (0.0f64, 1.0f64);
        let gschritt = if slide_halbtoene != 0.0 { ziel.powf(1.0 / n_hold as f64) } else { 1.0 };
        let mut glide = 1.0f64;
        let nyquist = srf / 2.0;
        let zwei_pi = 2.0 * PI64;
        for (i, out) in buf.iter_mut().enumerate() {
            if i % NEU_AB == 0 {
                if mit_vib {
                    let a = vw * i as f64;
                    vsin = a.sin();
                    vcos = a.cos();
                }
                if slide_halbtoene != 0.0 {
                    glide = ziel.powf((i.min(n_hold) as f64 / n_hold as f64).min(1.0));
                }
            }
            let vib = if mit_vib { 1.0 + vib_depth * vsin } else { 1.0 };
            let mut v = 0.0;
            for k in 0..layers {
                let schritt = (basis[k] * glide * vib).clamp(1.0, nyquist) / srf;
                let mut p = phase[k] + schritt;
                if p >= 1.0 { p -= 1.0; }
                phase[k] = p;
                v += match welle {
                    Welle::Sinus => {
                        if i % NEU_AB == 0 {
                            let a = zwei_pi * p;
                            zeiger[k] = (a.cos(), a.sin());
                            let b = zwei_pi * schritt;
                            dreh[k] = (b.cos(), b.sin());
                        } else {
                            if variiert && i % SCHRITT_AB == 0 {
                                let b = zwei_pi * schritt;
                                dreh[k] = (b.cos(), b.sin());
                            }
                            let (c, s) = zeiger[k];
                            let (dc, ds) = dreh[k];
                            zeiger[k] = (c * dc - s * ds, s * dc + c * ds);
                        }
                        zeiger[k].1
                    }
                    w => w.wert(p),
                };
            }
            *out = v / layers as f64;
            if mit_vib {
                let ns = vsin * vc + vcos * vs;
                vcos = vcos * vc - vsin * vs;
                vsin = ns;
            }
            if slide_halbtoene != 0.0 && i < n_hold {
                glide *= gschritt;
            }
        }
    }
    huellkurve_n(&mut buf, n_hold, na, nd, sustain);
    buf
}

/// Die Huellkurve von AUDIO_NOTE und SAMPLE_NOTE: Attack, Decay auf den
/// Sustain-Pegel innerhalb der gehaltenen `n_hold` Werte, danach faellt
/// der Rest des Puffers (das Release) vom erreichten Pegel auf null.
fn huellkurve(buf: &mut [f64], n_hold: usize, attack_ms: i64, decay_ms: i64,
              sustain: f64, sr: u32) {
    let srf = sr as f64;
    let n_hold = n_hold.min(buf.len());
    let na = ((srf * attack_ms as f64 / 1000.0) as usize).min(n_hold);
    let nd = ((srf * decay_ms as f64 / 1000.0) as usize).min(n_hold - na);
    huellkurve_n(buf, n_hold, na, nd, sustain.clamp(0.0, 1.0));
}

fn huellkurve_n(buf: &mut [f64], n_hold: usize, na: usize, nd: usize, sustain: f64) {
    let mut pegel_am_ende = sustain;
    for (i, b) in buf.iter_mut().enumerate().take(n_hold) {
        let env = if i < na {
            i as f64 / na as f64
        } else if i < na + nd {
            1.0 - (1.0 - sustain) * ((i - na) as f64 / nd as f64)
        } else { sustain };
        pegel_am_ende = env;
        *b *= env;
    }
    let nr = buf.len().saturating_sub(n_hold);
    for i in 0..nr {
        buf[n_hold + i] *= pegel_am_ende * (1.0 - i as f64 / nr as f64);
    }
}

/// 16-Bit-PCM (little endian, vorzeichenbehaftet) -> -1..1, geteilt durch
/// 32768 wie der Leser der Qt-Fassung.
fn pcm16_zu_float(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
        .collect()
}

/// Wohin eine fortlaufende Lesestelle `pos` in einer Loop-Region faellt.
/// Vor dem Ende der Region bleibt sie, wie sie ist.
fn loop_falten(pos: f64, ls: f64, le: f64, art: LoopArt) -> f64 {
    if pos < le { return pos; }
    let span = le - ls;
    let rel = pos - le;
    match art {
        LoopArt::Vorwaerts => ls + rel % span,
        LoopArt::Pingpong => {
            let tri = rel % (2.0 * span);
            if tri <= span { le - tri } else { ls + (tri - span) }
        }
    }
}

/// Eine Stimme aus einem Sample: `n` Werte, Schrittweite `schritt` durch
/// die Quelle (Tonhoehe und Abtastrate darin), linear interpoliert. Ein
/// `slide` gleitet exponentiell ueber die gehaltenen `n_hold` Werte zum
/// Ziel und bleibt dann dort (wie bei AUDIO_NOTE). Ohne Loop folgt nach dem
/// Ende der Quelle Stille; mit Loop haelt die Region den Ton.
fn sample_stimme(data: &[f32], schritt: f64, n_hold: usize, n: usize, slide: f64,
                 schleife: Option<(usize, usize, LoopArt)>) -> Vec<f64> {
    let len = data.len();
    let mut out = vec![0.0f64; n];
    if len == 0 || !(schritt > 0.0) { return out; }
    let lerp = |p: f64| -> f64 {
        let i = p.floor() as usize;
        if i + 1 >= len { return data[i.min(len - 1)] as f64; }
        let f = p - i as f64;
        data[i] as f64 * (1.0 - f) + data[i + 1] as f64 * f
    };
    let ziel = 2f64.powf(slide / 12.0);
    let mut pos = 0.0f64;
    for (i, o) in out.iter_mut().enumerate() {
        let p = match schleife {
            Some((ls, le, art)) => loop_falten(pos, ls as f64, le as f64, art),
            None => {
                if pos > (len - 1) as f64 { break; }
                pos
            }
        };
        *o = lerp(p);
        let glide = if slide != 0.0 {
            ziel.powf((i.min(n_hold) as f64 / n_hold.max(1) as f64).min(1.0))
        } else { 1.0 };
        pos += schritt * glide;
    }
    out
}

fn build_sfx_buffer(wf: &str, base_freq: f64, slide: f64, n: usize,
                    na: usize, nd: usize, vib_depth: f64, vib_speed: f64,
                    sr: u32, fx: SidFx) -> Vec<f64> {
    let mut buf = vec![0.0f64; n];
    let mut phase = 0.0f64;
    for i in 0..n {
        let t = i as f64 / sr as f64;
        let mut freq = base_freq + slide * t;
        if vib_depth > 0.0 && vib_speed > 0.0 {
            freq *= 1.0 + vib_depth * (2.0 * PI64 * vib_speed * t).sin();
        }
        freq = freq.clamp(20.0, sr as f64 / 2.0);
        buf[i] = if wf == "noise" {
            rng_uniform()
        } else {
            phase += 2.0 * PI64 * freq / sr as f64;
            if wf == "square" {
                // Pulsbreite (ph mod 1 < duty); duty=0.5 == sign(sin) (alt).
                let ph = phase / (2.0 * PI64);
                let frac = ph - ph.floor();
                let duty_t = if fx.pwm_depth > 0.0 && fx.pwm_speed > 0.0 {
                    fx.duty + fx.pwm_depth * (2.0 * PI64 * fx.pwm_speed * t).sin()
                } else { fx.duty }.clamp(0.05, 0.95);
                if frac < duty_t { 1.0 } else { -1.0 }
            } else {
                phase_value(wf, phase)
            }
        };
    }
    if fx.flt_cutoff > 0.0 {
        svf_lowpass(&mut buf, fx.flt_cutoff, fx.flt_sweep, fx.flt_res, sr);
    }
    for i in 0..n {
        let env = if na > 0 && i < na {
            i as f64 / na as f64
        } else if nd > 0 && i >= n - nd {
            (n - 1 - i) as f64 / nd as f64
        } else { 1.0 };
        buf[i] = (buf[i] * env).clamp(-1.0, 1.0);
    }
    buf
}

fn resample(data: &[f32], sr: u32, ratio: f64, dur_ms: i64,
            loop_start: usize, loop_end: usize, art: LoopArt) -> Vec<f64> {
    let n = data.len();
    if n == 0 { return Vec::new(); }
    let lerp = |pos: f64| -> f64 {
        let i = pos.floor() as usize;
        if i + 1 >= n { return *data.get(i.min(n - 1)).unwrap_or(&0.0) as f64; }
        let frac = pos - i as f64;
        (data[i] as f64) * (1.0 - frac) + (data[i + 1] as f64) * frac
    };
    if dur_ms <= 0 {
        let out_len = ((n as f64) / ratio).floor() as usize;
        let mut out = Vec::with_capacity(out_len);
        let mut pos = 0.0;
        for _ in 0..out_len { out.push(lerp(pos)); pos += ratio; }
        out
    } else {
        let out_len = (sr as f64 * dur_ms as f64 / 1000.0) as usize;
        let loop_on = loop_end > loop_start;
        let (ls, le) = (loop_start as f64, loop_end as f64);
        let mut out = Vec::with_capacity(out_len);
        let mut pos = 0.0;
        for _ in 0..out_len {
            if loop_on {
                out.push(lerp(loop_falten(pos, ls, le, art)));
            } else if pos >= n as f64 {
                out.push(0.0);
            } else {
                out.push(lerp(pos));
            }
            pos += ratio;
        }
        out
    }
}

fn lofi_chain(buf: &mut [f64], sr: u32, bits: u32, cutoff: f64) {
    if bits >= 1 && bits < 24 {
        let levels = (1u64 << bits) as f64;
        let half = levels / 2.0;
        for s in buf.iter_mut() {
            *s = ((*s * half).round() / half).clamp(-1.0, 1.0);
        }
    }
    if cutoff > 0.0 && sr > 0 {
        let dt = 1.0 / sr as f64;
        let rc = 1.0 / (2.0 * PI64 * cutoff);
        let alpha = dt / (rc + dt);
        let mut y = 0.0;
        for s in buf.iter_mut() {
            y += alpha * (*s - y);
            *s = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{build_note_buffer, huellkurve_n, phase_value, PI64, build_sfx_buffer, db, lofi_chain, pendulum_pos, resample,
                svf_lowpass, Decibels, FadeCurve, SidFx, yaw_quat,
                LoopArt, loop_falten, sample_stimme, pcm16_zu_float, huellkurve};
    use kira::Tweenable;

    #[test]
    fn pcm16_wie_der_qt_leser() {
        // 0, 16384, -32768, 32767 little endian
        let b = [0u8, 0, 0, 0x40, 0, 0x80, 0xff, 0x7f];
        let f = pcm16_zu_float(&b);
        assert_eq!(f, vec![0.0, 0.5, -1.0, 32767.0 / 32768.0]);
    }

    #[test]
    fn loop_falten_vorwaerts_und_pingpong() {
        // Region 2..6 (Laenge 4): vor dem Ende unveraendert
        assert_eq!(loop_falten(5.0, 2.0, 6.0, LoopArt::Pingpong), 5.0);
        // vorwaerts: 6 -> 2, 7 -> 3, 10 -> 2
        assert_eq!(loop_falten(6.0, 2.0, 6.0, LoopArt::Vorwaerts), 2.0);
        assert_eq!(loop_falten(7.0, 2.0, 6.0, LoopArt::Vorwaerts), 3.0);
        assert_eq!(loop_falten(10.0, 2.0, 6.0, LoopArt::Vorwaerts), 2.0);
        // pingpong (wie die Qt-Fassung): 7 -> 5, 10 -> 2, 11 -> 3, 14 -> 6
        assert_eq!(loop_falten(7.0, 2.0, 6.0, LoopArt::Pingpong), 5.0);
        assert_eq!(loop_falten(10.0, 2.0, 6.0, LoopArt::Pingpong), 2.0);
        assert_eq!(loop_falten(11.0, 2.0, 6.0, LoopArt::Pingpong), 3.0);
        assert_eq!(loop_falten(14.0, 2.0, 6.0, LoopArt::Pingpong), 6.0);
    }

    #[test]
    fn stimme_ohne_loop_endet_mit_stille() {
        let data = [1.0f32, 1.0, 1.0, 1.0];
        let out = sample_stimme(&data, 1.0, 10, 10, 0.0, None);
        assert_eq!(&out[..4], &[1.0, 1.0, 1.0, 1.0]);
        assert!(out[4..].iter().all(|&v| v == 0.0));
    }

    #[test]
    fn stimme_mit_loop_haelt_und_oktave_verdoppelt_den_schritt() {
        let data: Vec<f32> = (0..8).map(|i| i as f32).collect();
        // Schritt 2 = eine Oktave hoeher: 0, 2, 4, 6, dann im Loop 4..8
        let out = sample_stimme(&data, 2.0, 12, 12, 0.0, Some((4, 8, LoopArt::Vorwaerts)));
        assert_eq!(&out[..6], &[0.0, 2.0, 4.0, 6.0, 4.0, 6.0]);
        let pp = sample_stimme(&data, 1.0, 12, 12, 0.0, Some((4, 8, LoopArt::Pingpong)));
        assert_eq!(&pp[..12], &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 7.0, 7.0, 6.0, 5.0]);
    }

    #[test]
    fn stimme_mit_slide_wird_schneller() {
        let data: Vec<f32> = (0..10000).map(|i| i as f32).collect();
        let ohne = sample_stimme(&data, 1.0, 100, 100, 0.0, None);
        let mit = sample_stimme(&data, 1.0, 100, 100, 12.0, None);
        assert!((ohne[99] - 99.0).abs() < 1e-9);
        assert!(mit[99] > 130.0 && mit[99] < 150.0, "{}", mit[99]);
    }

    #[test]
    fn huellkurve_haelt_sustain_und_klingt_aus() {
        let mut b = vec![1.0f64; 2000];
        huellkurve(&mut b, 1000, 0, 100, 0.5, 1000);
        assert!((b[0] - 1.0).abs() < 1e-9);
        assert!((b[500] - 0.5).abs() < 1e-9);
        assert!((b[1000] - 0.5).abs() < 1e-9);
        assert!((b[1500] - 0.25).abs() < 1e-9);
        assert!(b[1999] < 0.001);
    }

    #[test]
    fn resample_octave_up_halves_length() {
        let data: Vec<f32> = (0..100).map(|i| i as f32 / 100.0).collect();
        let out = resample(&data, 44100, 2.0, 0, 0, 0, LoopArt::Vorwaerts);
        assert_eq!(out.len(), 50);
        assert!((out[10] - 0.20).abs() < 1e-6);
    }
    #[test]
    fn resample_duration_with_loop_repeats_region() {
        let data: Vec<f32> = vec![10.0, 20.0, 30.0, 40.0];
        let out = resample(&data, 1000, 1.0, 10, 1, 3, LoopArt::Vorwaerts);
        assert_eq!(out.len(), 10);
        assert!((out[3] - 20.0).abs() < 1e-6);
        assert!((out[4] - 30.0).abs() < 1e-6);
    }
    #[test]
    fn lofi_bitcrush_quantizes() {
        let mut buf = vec![0.1, 0.6, -0.9];
        lofi_chain(&mut buf, 44100, 2, 0.0);
        assert!((buf[1] - 0.5).abs() < 1e-9);
    }
    #[test]
    fn pendulum_starts_left() {
        assert!(pendulum_pos(0.0, 4.0, 1.0).abs() < 1e-9);
        assert!((pendulum_pos(2.0, 4.0, 1.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn square_duty_default_matches_sign_of_sin() {
        // duty=0.5 (Default) muss exakt die alte sign(sin)-Rechteckwelle sein.
        let n = 441;
        let buf = build_sfx_buffer("square", 440.0, 0.0, n, 0, 0, 0.0, 0.0,
                                   44100, SidFx::default());
        let mut phase = 0.0f64;
        for v in buf.iter().take(n) {
            phase += 2.0 * super::PI64 * 440.0 / 44100.0;
            let expect = if phase.sin() >= 0.0 { 1.0 } else { -1.0 };
            assert!((v - expect).abs() < 1e-9);
        }
    }

    #[test]
    fn square_duty_narrow_spends_less_time_high() {
        // Schmale Pulsbreite (10%) -> Welle ist ueberwiegend bei -1.
        let n = 4410;
        let fx = SidFx { duty: 0.1, ..SidFx::default() };
        let buf = build_sfx_buffer("square", 220.0, 0.0, n, 0, 0, 0.0, 0.0, 44100, fx);
        let high = buf.iter().filter(|&&v| v > 0.0).count();
        assert!(high < n / 3, "schmaler Puls sollte selten high sein, war {high}/{n}");
    }

    #[test]
    fn svf_lowpass_attenuates_high_freq() {
        // Hochfrequentes Signal durch einen tiefen Cutoff -> deutlich leiser.
        let n = 4410;
        let mut sig: Vec<f64> = (0..n)
            .map(|i| (2.0 * super::PI64 * 8000.0 * i as f64 / 44100.0).sin())
            .collect();
        let before = sig.iter().map(|v| v.abs()).fold(0.0, f64::max);
        svf_lowpass(&mut sig, 300.0, 0.0, 0.0, 44100);
        let after = sig.iter().skip(n / 2).map(|v| v.abs()).fold(0.0, f64::max);
        assert!(after < before * 0.5, "Tiefpass sollte 8kHz daempfen: {after} vs {before}");
    }

    #[test]
    fn svf_sweep_bis_nyquist_bleibt_endlich_und_klingt_aus() {
        // Eine Saege, deren Filter sich ueber vier Sekunden bis weit ueber
        // 10 kHz oeffnet (wie die Hoerner in Lichterglanz), dann Stille: der
        // Filter darf nicht aufschaukeln -- kein NaN, und in der Stille
        // danach klingt er aus, statt an der Begrenzung zu kleben.
        for res in [0.0, 0.25, 0.6, 0.95] {
            let sr = 44100u32;
            let n = sr as usize * 4;
            let mut sig: Vec<f64> = (0..n)
                .map(|i| if i < n - sr as usize { ((i as f64 * 600.0 / sr as f64) % 1.0) * 2.0 - 1.0 } else { 0.0 })
                .collect();
            svf_lowpass(&mut sig, 1300.0, 6000.0, res, sr);
            assert!(sig.iter().all(|v| v.is_finite()), "NaN/inf bei Resonanz {res}");
            let ende = sig[n - 2000..].iter().map(|v| v.abs()).fold(0.0, f64::max);
            assert!(ende < 0.01, "Filter schwingt in der Stille weiter (Resonanz {res}): {ende}");
        }
    }

    #[test]
    fn svf_cutoff_zero_is_bypass() {
        let mut sig = vec![0.3, -0.7, 0.5, -0.2];
        let copy = sig.clone();
        svf_lowpass(&mut sig, 0.0, 0.0, 0.0, 44100);
        assert_eq!(sig, copy);
    }

    #[test]
    fn fade_curve_parse_accepts_known_names_case_insensitive() {
        assert!(matches!(FadeCurve::parse("", "X").unwrap(), FadeCurve::Linear));
        assert!(matches!(FadeCurve::parse("LINEAR", "X").unwrap(), FadeCurve::Linear));
        assert!(matches!(FadeCurve::parse("In", "X").unwrap(), FadeCurve::In));
        assert!(matches!(FadeCurve::parse("OUT", "X").unwrap(), FadeCurve::Out));
        assert!(matches!(FadeCurve::parse("inout", "X").unwrap(), FadeCurve::InOut));
        assert!(FadeCurve::parse("bounce", "X").is_err());
    }

    #[test]
    fn fade_curve_endpoints_are_fixed() {
        // Jede Kurve muss bei t=0 -> 0 und t=1 -> 1 beginnen/enden (sonst
        // springt die Lautstaerke am Fade-Rand).
        for c in [FadeCurve::Linear, FadeCurve::In, FadeCurve::Out, FadeCurve::InOut] {
            assert!((c.apply(0.0) - 0.0).abs() < 1e-6);
            assert!((c.apply(1.0) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn fade_curve_matches_kira_easing_powi2() {
        // FadeCurve::apply() dupliziert Kiras Easing::{In,Out,InOut}Powi(2)-
        // Mathematik fuer den Modul-Fade-Pfad (kein Kira-Tween beteiligt) --
        // muss exakt uebereinstimmen, sonst klingen MOD-Fades anders als
        // Stream/Static-Fades mit derselben Kurve.
        let samples = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];
        for &t in &samples {
            let in_expect = t * t;
            let out_expect = 1.0 - (1.0 - t) * (1.0 - t);
            let inout_expect = if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t) * (1.0 - t) };
            assert!((FadeCurve::In.apply(t) - in_expect).abs() < 1e-6);
            assert!((FadeCurve::Out.apply(t) - out_expect).abs() < 1e-6);
            assert!((FadeCurve::InOut.apply(t) - inout_expect).abs() < 1e-6);
        }
    }

    #[test]
    fn module_fade_ramp_matches_kira_decibels_tween() {
        // Review-Fund: der MOD/XM-Modul-Fade-Pfad (ModuleSound::process)
        // interpolierte bisher DIREKT die lineare Amplitude (`ramp_start +
        // (tgt - ramp_start) * t`), waehrend der Kira-Tween-Pfad (AUDIO_PLAY/
        // STOP/AUDIO_MUSIC_PLAY/STOP fade_in/out_ms) ueber Kiras `Tweenable
        // for Decibels` linear-in-DEZIBEL interpoliert und erst am Ende
        // exponentiell zu Amplitude konvertiert -- zwei unterschiedliche
        // Kurven fuer denselben Start/Ziel-Wert (dB ist eine log-Skala).
        // Dieser Test verifiziert, dass die (jetzt korrigierte) Formel im
        // Modul-Pfad exakt Kiras eigene `Decibels::interpolate` +
        // `as_amplitude` nachbildet, statt nur die Formung (FadeCurve::apply)
        // gegen sich selbst zu pruefen wie `fade_curve_matches_kira_easing_powi2`.
        let vol_pairs = [(1.0, 0.0), (0.0, 1.0), (0.3, 0.8), (0.6, 0.1)];
        let ts = [0.0f32, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];
        for &(v_start, v_target) in &vol_pairs {
            for &t in &ts {
                // Modul-Pfad-Formel (audio.rs ModuleSound::process).
                let db_start = db(v_start).0;
                let db_tgt = db(v_target).0;
                let got = Decibels(db_start + (db_tgt - db_start) * t).as_amplitude();
                // Kiras eigene Tweenable-Interpolation ueber Decibels.
                let expect = Decibels::interpolate(db(v_start), db(v_target), t as f64).as_amplitude();
                assert!((got - expect).abs() < 1e-5,
                    "v_start={v_start} v_target={v_target} t={t}: got {got}, expected {expect} (Kira-Tween)");
            }
        }
    }

    #[test]
    fn fade_curve_in_starts_slower_than_out() {
        // "in" beschleunigt erst spaet (leiser Start), "out" ist frueh schon
        // lauter -- am selben t muss out >= in gelten (ausser an den Enden).
        for t in [0.1, 0.3, 0.5, 0.7, 0.9] {
            assert!(FadeCurve::Out.apply(t) >= FadeCurve::In.apply(t));
        }
    }

    #[test]
    fn yaw_quat_zero_is_identity() {
        // 0 Grad = unrotiert -> Kiras Default-Blickrichtung (-Z) bleibt.
        let q = yaw_quat(0.0);
        assert!((q.s - 1.0).abs() < 1e-6);
        assert!(q.v.x.abs() < 1e-6);
        assert!(q.v.y.abs() < 1e-6);
        assert!(q.v.z.abs() < 1e-6);
    }

    #[test]
    fn yaw_quat_is_unit_length() {
        // Jede gueltige Rotation muss ein Einheits-Quaternion sein, sonst
        // verzerrt Kira die Panning-Berechnung.
        for deg in [0.0, 45.0, 90.0, 180.0, -90.0, 270.0, 720.0] {
            let q = yaw_quat(deg);
            let len_sq = q.s * q.s + q.v.x * q.v.x + q.v.y * q.v.y + q.v.z * q.v.z;
            assert!((len_sq - 1.0).abs() < 1e-5, "deg={deg} len_sq={len_sq}");
        }
    }

    #[test]
    fn yaw_quat_90_degrees_matches_expected_components() {
        // 90 Grad um Y: s=cos(45deg), v.y=sin(45deg), x/z bleiben 0.
        let q = yaw_quat(90.0);
        let expect = (std::f64::consts::FRAC_PI_4).cos() as f32;
        assert!((q.s - expect).abs() < 1e-6);
        assert!((q.v.y - expect).abs() < 1e-6);
        assert!(q.v.x.abs() < 1e-6);
        assert!(q.v.z.abs() < 1e-6);
    }
    // --- AUDIO_NOTE: die Huellkurve, nachgemessen -----------------------
    fn huelle(buf: &[f64], sr: u32, fenster_ms: u32) -> Vec<f64> {
        let f = (sr * fenster_ms / 1000) as usize;
        buf.chunks(f).map(|c| c.iter().fold(0.0f64, |m, v| m.max(v.abs()))).collect()
    }

    #[test]
    fn note_laenge_ist_dauer_plus_release() {
        let b = build_note_buffer("square", 220.0, 400, 0, 0, 1.0, 100, 0.0, 0.0, 0.0, 0.0, 1000);
        assert_eq!(b.len(), 500);
    }

    #[test]
    fn note_sustain_null_verstummt_obwohl_gehalten() {
        // Klavier: Decay 200 ms auf 0, danach 600 ms "gehalten" -- aber still.
        let b = build_note_buffer("square", 220.0, 800, 2, 200, 0.0, 0, 0.0, 0.0, 0.0, 0.0, 8000);
        let h = huelle(&b, 8000, 10);
        assert!(h[1] > 0.5, "{:?}", &h[..4]);
        assert!(h[30..].iter().all(|&v| v < 0.01), "nach dem Decay ist nichts mehr da");
    }

    #[test]
    fn note_sustain_pegel_bleibt_stehen() {
        let b = build_note_buffer("square", 220.0, 800, 0, 100, 0.5, 0, 0.0, 0.0, 0.0, 0.0, 8000);
        let h = huelle(&b, 8000, 10);
        assert!((h[30] - 0.5).abs() < 0.05 && (h[70] - 0.5).abs() < 0.05, "{} {}", h[30], h[70]);
    }

    #[test]
    fn note_release_beginnt_am_gehaltenen_pegel_und_endet_bei_null() {
        let b = build_note_buffer("square", 220.0, 200, 0, 0, 0.5, 200, 0.0, 0.0, 0.0, 0.0, 8000);
        let h = huelle(&b, 8000, 10);
        assert!((h[19] - 0.5).abs() < 0.06, "vor dem Release: Sustain-Pegel, {}", h[19]);
        assert!((h[30] - 0.25).abs() < 0.06, "Mitte des Release: die Haelfte davon, {}", h[30]);
        assert!(h[39] < 0.06, "am Ende: null, {}", h[39]);
    }

    #[test]
    fn note_kurze_note_schuetzt_den_attack() {
        // 10 ms gehalten, aber 50 ms Attack + 50 ms Decay verlangt: der Attack
        // bekommt alles, Decay faellt weg -- die Note darf nicht stumm sein.
        let b = build_note_buffer("square", 220.0, 10, 50, 50, 0.0, 0, 0.0, 0.0, 0.0, 0.0, 8000);
        assert_eq!(b.len(), 80);
        assert!(b.iter().fold(0.0f64, |m, v| m.max(v.abs())) > 0.9);
    }

    #[test]
    fn note_slide_verdoppelt_die_frequenz() {
        let sr = 8000;
        let b = build_note_buffer("sine", 100.0, 1000, 0, 0, 1.0, 0, 0.0, 0.0, 0.0, 12.0, sr);
        let hz = |von: usize, bis: usize| -> f64 {
            let seg = &b[von..bis];
            let kreuz = seg.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
            kreuz as f64 / 2.0 / ((bis - von) as f64 / sr as f64)
        };
        assert!((hz(0, 800) - 100.0).abs() < 15.0, "{}", hz(0, 800));
        assert!((hz(7200, 8000) - 200.0).abs() < 15.0, "{}", hz(7200, 8000));
    }

    /// Die schnelle Fassung von build_note_buffer liefert dieselben Werte
    /// wie die alte (Text je Wert, Phase unbegrenzt, Sinus, Vibrato und
    /// Slide je Wert exakt) -- bis auf 1e-4 (mit Vibrato oder Slide wird der
    /// Dreh-Schritt nur alle 8 Werte neu gerechnet), ohne beides bis auf
    /// Rundung (1e-7). An der Sprungstelle von Saege und Rechteck kann ein
    /// einzelner Wert auf die andere Seite kippen; das duerfen hoechstens
    /// ganz wenige sein.
    #[test]
    fn schnelle_note_gleicht_der_alten() {
        fn alt(wf: &str, freq: f64, dauer_ms: i64, a: i64, d: i64, sus: f64, r: i64,
               vd: f64, vs: f64, det: f64, sl: f64, sr: u32) -> Vec<f64> {
            let srf = sr as f64;
            let n_hold = ((srf * dauer_ms as f64 / 1000.0) as usize).max(1);
            let nr = (srf * r as f64 / 1000.0) as usize;
            let n = n_hold + nr;
            let na = ((srf * a as f64 / 1000.0) as usize).min(n_hold);
            let nd = ((srf * d as f64 / 1000.0) as usize).min(n_hold - na);
            let mut buf = vec![0.0f64; n];
            let layers = if det > 0.0 { 2 } else { 1 };
            let f2 = freq * 2f64.powf(det / 1200.0);
            let mut phase = [0.0f64; 2];
            let ziel = 2f64.powf(sl / 12.0);
            for (i, out) in buf.iter_mut().enumerate() {
                let t = i as f64 / srf;
                let glide = if sl != 0.0 { ziel.powf((i.min(n_hold) as f64 / n_hold as f64).min(1.0)) } else { 1.0 };
                let vib = if vd > 0.0 && vs > 0.0 { 1.0 + vd * (2.0 * PI64 * vs * t).sin() } else { 1.0 };
                let mut v = 0.0;
                for (k, base) in [freq, f2].iter().enumerate().take(layers) {
                    let f = (base * glide * vib).clamp(1.0, srf / 2.0);
                    phase[k] += 2.0 * PI64 * f / srf;
                    v += phase_value(wf, phase[k]);
                }
                *out = v / layers as f64;
            }
            huellkurve_n(&mut buf, n_hold, na, nd, sus.clamp(0.0, 1.0));
            buf
        }
        let faelle: [(&str, f64, f64, f64, f64, f64); 7] = [
            ("sine", 440.0, 0.0, 0.0, 0.0, 0.0),
            ("sine", 220.0, 0.0045, 4.3, 7.0, 0.0),
            ("saw", 110.0, 0.0, 0.0, 9.0, 0.0),
            ("saw", 523.25, 0.003, 5.0, 0.0, 12.0),
            ("square", 82.4, 0.0, 0.0, 11.0, -7.0),
            ("triangle", 1046.5, 0.01, 6.0, 0.0, 0.0),
            ("sine", 57.0, 0.0, 0.0, 0.0, 24.0),
        ];
        for (wf, f, vd, vs, det, sl) in faelle {
            let neu = build_note_buffer(wf, f, 3550, 30, 600, 0.7, 900, vd, vs, det, sl, 44100);
            let ref_ = alt(wf, f, 3550, 30, 600, 0.7, 900, vd, vs, det, sl, 44100);
            assert_eq!(neu.len(), ref_.len());
            let gross = neu.iter().zip(&ref_).filter(|(a, b)| (*a - *b).abs() > 1e-4).count();
            // an der Sprungstelle der Saege rutscht der Sprung um einen Wert, wenn
            // beide Fassungen die Umdrehung verschieden runden: hoechstens 0,1 %
            assert!(gross * 1000 < neu.len(), "{} {}: {} Werte weichen ab", wf, f, gross);
            // ohne Vibrato und Slide ist der Zeiger genauer: dort 1e-7 (die alte
            // Fassung verliert mit der wachsenden Phase selbst schon 1e-8)
            if vd == 0.0 && sl == 0.0 && wf == "sine" {
                let m = neu.iter().zip(&ref_).map(|(a, b)| (a - b).abs()).fold(0.0f64, f64::max);
                assert!(m < 1e-7, "{} {}: {}", wf, f, m);
            }
        }
    }

}
