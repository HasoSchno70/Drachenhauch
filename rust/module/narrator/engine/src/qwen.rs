//! Qwen3-TTS ueber qwentts.cpp (qwen.h, ABI 6) -- statisch dazugebaut.

use crate::sprecher::{Misslungen, Sprecher, Stimme};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};

const ABI: c_int = 6;

#[repr(C)]
struct Init {
    abi: c_int,
    talker: *const c_char,
    codec: *const c_char,
    use_fa: bool,
    clamp_fp16: bool,
    max_batch: c_int,
    codec_chunk_sec: f32,
    device: *const c_char,
}

#[repr(C)]
struct Ton { samples: *mut f32, n: c_int, rate: c_int, kanaele: c_int }

#[repr(C)]
struct Vorlage { spk: *mut f32, spk_dim: c_int, codes: *mut i32, t: c_int, buecher: c_int }

type Abbrechen = unsafe extern "C" fn(*mut c_void) -> bool;

#[repr(C)]
struct Tts {
    abi: c_int,
    text: *const c_char,
    lang: *const c_char,
    instruct: *const c_char,
    speaker: *const c_char,
    ref_audio: *const f32,
    ref_n: c_int,
    ref_text: *const c_char,
    seed: i64,
    max_new_tokens: c_int,
    temperature: f32,
    top_k: c_int,
    top_p: f32,
    repetition_penalty: f32,
    sub_temperature: f32,
    sub_top_k: c_int,
    sub_top_p: f32,
    dump_dir: *const c_char,
    cancel: Option<Abbrechen>,
    cancel_daten: *mut c_void,
    on_chunk: *const c_void,
    on_chunk_daten: *mut c_void,
    ref_spk: *const f32,
    ref_spk_dim: c_int,
    ref_codes: *const i32,
    ref_t: c_int,
}

extern "C" {
    fn qt_last_error() -> *const c_char;
    fn qt_init_default_params(p: *mut Init);
    fn qt_init(p: *const Init) -> *mut c_void;
    fn qt_extract_voice_ref(q: *mut c_void, ton: *const f32, n: c_int, aus: *mut Vorlage) -> c_int;
    fn qt_voice_ref_free(v: *mut Vorlage);
    fn qt_tts_default_params(p: *mut Tts);
    fn qt_synthesize(q: *mut c_void, p: *const Tts, aus: *mut Ton) -> c_int;
    fn qt_audio_free(a: *mut Ton);
    fn qt_log_set(f: Option<unsafe extern "C" fn(c_int, *const c_char, *mut c_void)>, daten: *mut c_void);
    fn qt_model_type(q: *const c_void) -> *const c_char;
    fn qt_n_languages(q: *const c_void) -> c_int;
    fn qt_language_name(q: *const c_void, i: c_int) -> *const c_char;

    fn ggml_backend_load_all();
    fn ggml_backend_dev_count() -> usize;
    fn ggml_backend_dev_get(i: usize) -> *mut c_void;
    fn ggml_backend_dev_type(d: *mut c_void) -> c_int;
    fn ggml_backend_dev_name(d: *mut c_void) -> *const c_char;
    fn ggml_backend_dev_description(d: *mut c_void) -> *const c_char;
    fn ggml_backend_dev_memory(d: *mut c_void, frei: *mut usize, ganz: *mut usize);
}

unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

unsafe extern "C" fn mitschrift(stufe: c_int, was: *const c_char, _: *mut c_void) {
    // 2 = Warnung; NARRATOR_LOG=1 zeigt alles
    static ALLES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if stufe >= 2 || *ALLES.get_or_init(|| std::env::var_os("NARRATOR_LOG").is_some()) { eprintln!("{}", text(was)); }
}

const GB: f64 = 1e9;

/// So viel Speicher braucht es, um `stapel` Texte zugleich zu rechnen: das
/// Modell selbst und dazu, was beim Rechnen liegt (gemessen mit dem Modell
/// 1.7B in Q8).
fn bedarf(dateien: f64, stapel: usize) -> f64 {
    let dazu = match stapel { 0 | 1 => 3.0, 2 => 3.2, 3 | 4 => 4.0, 5 | 6 => 5.0, _ => 5.9 };
    dateien + dazu * GB
}

/// So viel laesst Windows keinem Programm: darueber lagert es aus.
const RAND: f64 = 0.8e9;

/// Der groesste Stapel bis `hoechstens`, der in `frei` passt; 0 = keiner.
fn stapel_fuer(dateien: f64, frei: f64, hoechstens: usize) -> usize {
    [8, 6, 4, 3, 2, 1].into_iter().find(|&n| n <= hoechstens && bedarf(dateien, n) <= frei).unwrap_or(0)
}

/// Talker und Tokenizer im Ordner des Modells, gleich in welcher Feinheit.
fn dateien(ordner: &Path) -> Result<(PathBuf, PathBuf), String> {
    let mut alle: Vec<PathBuf> = std::fs::read_dir(ordner).map_err(|e| format!("{}: {e}", ordner.display()))?
        .flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf"))).collect();
    alle.sort();
    let finden = |wort: &str| alle.iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(wort))).cloned();
    match (finden("talker"), finden("tokenizer")) {
        (Some(t), Some(k)) => Ok((t, k)),
        (None, _) => Err(format!("in '{}' fehlt *talker*.gguf", ordner.display())),
        _ => Err(format!("in '{}' fehlt *tokenizer*.gguf", ordner.display())),
    }
}

pub struct Qwen {
    q: *mut c_void,
    geraet: String,
    stapel: usize,
    sprachen: Vec<String>,
}

// qt_synthesize und qt_extract_voice_ref sind fadenfest (qwen.h)
unsafe impl Send for Qwen {}
unsafe impl Sync for Qwen {}

struct Nachahmung { v: Vorlage, sprache: CString, wortlaut: CString }
unsafe impl Send for Nachahmung {}
unsafe impl Sync for Nachahmung {}
impl Stimme for Nachahmung { fn als_any(&self) -> &dyn std::any::Any { self } }
impl Drop for Nachahmung { fn drop(&mut self) { unsafe { qt_voice_ref_free(&mut self.v) } } }

impl Qwen {
    pub fn laden(ordner: &Path, hoechstens: usize) -> Result<Qwen, String> {
        #[cfg(target_arch = "x86_64")]
        if !std::arch::is_x86_feature_detected!("avx2") { return Err("der Prozessor ist zu alt (AVX2 fehlt)".into()); }
        let (talker, codec) = dateien(ordner)?;
        let groesse: f64 = [&talker, &codec].iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0) as f64).sum();
        let c = |p: &Path| CString::new(p.to_string_lossy().as_bytes()).map_err(|e| e.to_string());
        let (talker, codec) = (c(&talker)?, c(&codec)?);
        unsafe {
            qt_log_set(Some(mitschrift), std::ptr::null_mut());
            ggml_backend_load_all();
            // Eine Karte (1) vor einer im Prozessor (2); darunter die mit dem
            // meisten freien Speicher.
            let belegt = crate::belegt::belegt();
            let mut karten = Vec::new();
            for i in 0..ggml_backend_dev_count() {
                let d = ggml_backend_dev_get(i);
                let (mut frei, mut ganz) = (0usize, 0usize);
                ggml_backend_dev_memory(d, &mut frei, &mut ganz);
                let art = ggml_backend_dev_type(d);
                if let (1, Some(b)) = (art, belegt) { frei = frei.min((ganz as f64 - RAND - b).max(0.0) as usize); }
                if std::env::var_os("NARRATOR_LOG").is_some() {
                    eprintln!("device {} ({}) type {art}, free {:.1} of {:.1} GB", text(ggml_backend_dev_name(d)), text(ggml_backend_dev_description(d)), frei as f64 / GB, ganz as f64 / GB);
                }
                if art == 1 || art == 2 { karten.push((art, frei as f64, ganz as f64, d)); }
            }
            karten.retain(|k| k.2 >= bedarf(groesse, 1));
            karten.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
            if std::env::var("NARRATOR_DEVICE").is_ok_and(|d| d.eq_ignore_ascii_case("cpu")) { karten.clear(); }
            let (stapel, name, geraet) = match karten.first() {
                Some(&(_, frei, _, d)) => {
                    let n = stapel_fuer(groesse, frei, hoechstens);
                    if n == 0 {
                        return Err(format!("auf {} sind nur {:.1} GB Speicher frei, es braucht {:.1} -- laeuft dort ein Spiel?", text(ggml_backend_dev_description(d)), frei / GB, bedarf(groesse, 1) / GB));
                    }
                    (n, text(ggml_backend_dev_name(d)), text(ggml_backend_dev_description(d)))
                }
                // ohne brauchbare Karte rechnet der Prozessor, sehr langsam
                None => (1, "CPU".to_string(), "CPU".to_string()),
            };
            let name = CString::new(name).unwrap();
            let mut p: Init = std::mem::zeroed();
            qt_init_default_params(&mut p);
            if p.abi != ABI { return Err(format!("qwen.h hat Schnittstelle {} statt {ABI}", p.abi)); }
            p.talker = talker.as_ptr();
            p.codec = codec.as_ptr();
            p.max_batch = stapel as c_int;
            p.device = name.as_ptr();
            let q = qt_init(&p);
            if q.is_null() {
                eprintln!("{}", text(qt_last_error()));
                return Err("das Modell laesst sich nicht laden (NARRATOR_LOG=1 zeigt, warum)".into());
            }
            let art = text(qt_model_type(q));
            if art != "base" { return Err(format!("das Modell ist '{art}', nur 'base' ahmt eine Stimme nach")); }
            let sprachen = (0..qt_n_languages(q)).map(|i| text(qt_language_name(q, i))).collect();
            Ok(Qwen { q, geraet, stapel, sprachen })
        }
    }
}

impl Sprecher for Qwen {
    fn geraet(&self) -> String { self.geraet.clone() }
    fn stapel(&self) -> usize { self.stapel }

    fn stimme(&self, sprache: &str, wortlaut: &str, ton: &[f32]) -> Result<Box<dyn Stimme>, String> {
        if sprache != "auto" && !self.sprachen.iter().any(|s| s == sprache) {
            return Err(format!("die Sprache '{sprache}' kennt das Modell nicht, nur {}", self.sprachen.join(", ")));
        }
        let c = |t: &str| CString::new(t).map_err(|e| e.to_string());
        let mut v = Vorlage { spk: std::ptr::null_mut(), spk_dim: 0, codes: std::ptr::null_mut(), t: 0, buecher: 0 };
        if unsafe { qt_extract_voice_ref(self.q, ton.as_ptr(), ton.len() as c_int, &mut v) } != 0 {
            return Err(unsafe { text(qt_last_error()) });
        }
        Ok(Box::new(Nachahmung { v, sprache: c(sprache)?, wortlaut: c(wortlaut)? }))
    }

    fn sprechen(&self, was: &str, stimme: &dyn Stimme, samen: i64, sekunden: f32, weiter: &(dyn Fn() -> bool + Sync)) -> Result<Vec<f32>, Misslungen> {
        let Some(s) = stimme.als_any().downcast_ref::<Nachahmung>() else { return Err(Misslungen::Grund("keine Stimme".into())) };
        let was = CString::new(was.replace('\0', " ")).unwrap();
        // ein schmaler Zeiger auf den breiten
        let weiter_ref: &(dyn Fn() -> bool + Sync) = weiter;
        unsafe extern "C" fn fragen(p: *mut c_void) -> bool { !(*(p as *const &(dyn Fn() -> bool + Sync)))() }
        unsafe {
            let mut p: Tts = std::mem::zeroed();
            qt_tts_default_params(&mut p);
            p.text = was.as_ptr();
            p.lang = if s.sprache.as_bytes() == b"auto" { std::ptr::null() } else { s.sprache.as_ptr() };
            p.seed = samen;
            // 12,5 Schritte je Sekunde Ton
            p.max_new_tokens = (sekunden * 12.5) as c_int;
            p.cancel = Some(fragen);
            p.cancel_daten = &weiter_ref as *const _ as *mut c_void;
            p.ref_spk = s.v.spk;
            p.ref_spk_dim = s.v.spk_dim;
            // ohne Wortlaut ahmt es nur den Klang nach
            if !s.wortlaut.as_bytes().is_empty() {
                p.ref_text = s.wortlaut.as_ptr();
                p.ref_codes = s.v.codes;
                p.ref_t = s.v.t;
            }
            let mut ton = Ton { samples: std::ptr::null_mut(), n: 0, rate: 0, kanaele: 0 };
            match qt_synthesize(self.q, &p, &mut ton) {
                0 => {
                    let aus = if ton.samples.is_null() { Vec::new() } else { std::slice::from_raw_parts(ton.samples, ton.n.max(0) as usize).to_vec() };
                    qt_audio_free(&mut ton);
                    Ok(aus)
                }
                -5 => Err(Misslungen::Abgebrochen),
                -3 | -4 => Err(Misslungen::Gestoert(text(qt_last_error()))),
                _ => Err(Misslungen::Grund(text(qt_last_error()))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stapel_nach_speicher() {
        let d = 2.37e9;
        assert_eq!(stapel_fuer(d, 11.0e9, 8), 8);
        assert_eq!(stapel_fuer(d, 11.0e9, 4), 4);
        assert_eq!(stapel_fuer(d, 7.0e9, 8), 4);
        assert_eq!(stapel_fuer(d, 5.5e9, 8), 1);
        assert_eq!(stapel_fuer(d, 5.0e9, 8), 0);
    }
}
