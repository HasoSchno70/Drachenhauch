//! Drachenhauch-Laufzeitwerte fuer die Rust-VM.
//!
//! Skalare (Int/Float/Str/Bool/Tuple) sind Wert-Typen (immutable). Arrays,
//! Maps und Instanzen sind Referenz-Typen (`Rc<RefCell<…>>`) -- Zuweisung
//! aliased, genau wie in der Python-VM (dort dasselbe Objekt im Slot).
//!
//! `fmt`/`truthy` muessen bit-identisch zu `drachenhauch/vm.py` sein.

use std::cell::RefCell;
use std::collections::HashMap;
use rustc_hash::FxHashMap;
use std::rc::Rc;

use crate::model::Func;

#[derive(Clone)]
pub enum Value {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<String>),
    Tuple(Rc<Vec<Value>>),
    FuncRef(Rc<str>),
    /// Eine an eine Instanz GEBUNDENE Methode (`f = spieler.tick`).
    ///
    /// Nach aussen ist das ein FUNCREF: `type_name()` sagt "FUNCREF", damit
    /// `DIM f AS FUNCREF` sie aufnimmt und jede Stelle, die einen Rueckruf
    /// erwartet (GUI_ON_*, TIMER_*, SORT), sie ohne Sonderfall annimmt. Der
    /// Unterschied liegt nur darin, dass beim Aufruf ein Empfaenger mitkommt.
    ///
    /// Der Methodenname liegt kleingeschrieben vor -- so legt der Compiler
    /// die Methoden-Schluessel ab (`resolve_method` sucht damit).
    BoundMethod(Rc<(Value, Rc<str>)>),
    /// Ein Lambda mit kopierten Locals (`FUNCTION(x) x > grenze`): der Name
    /// der erzeugten Funktion (`__lambda_N`) und die Werte, die beim Aufruf
    /// VOR die Argumente kommen. Nach aussen ein FUNCREF wie die anderen.
    Closure(Rc<(Rc<str>, Vec<Value>)>),
    CompMarker,
    Array(Rc<RefCell<DhArray>>),
    Map(Rc<RefCell<DhMap>>),
    Instance(Rc<RefCell<Instance>>),
    /// Modul `vec2`: immutabler 2D-Vektor (Wert-Semantik wie ein Skalar).
    Vec2(f64, f64),
    /// Modul `geld`: ein Betrag in Hundertstel-Cent (vier Nachkommastellen).
    /// Warum ein eigener Wert und nicht einfach INTEGER: so kann die Sprache
    /// `betrag + 1.0` ablehnen, statt es still zu rechnen.
    Geld(i64),
    /// Modul `m3d`: immutable 3D-Mathe-Typen. f32 hält `Value` kompakt
    /// (Vec4/Quat = 16 B wie Vec2) und ist render-nativ; DH-FLOAT-Getter casten
    /// zu f64. MAT4 ist geboxt (16 floats wären zu groß inline), column-major
    /// (raylib/OpenGL) -> direkte Konversion zu raylib::ffi::Matrix.
    Vec3(f32, f32, f32),
    Vec4(f32, f32, f32, f32),
    Quat(f32, f32, f32, f32),
    Mat4(Rc<[f32; 16]>),
    /// ENUM- / STATIC-CONST-Namespace (`State.PLAYING`, `Player.MAX_HP`).
    /// Liegt als CONST-Wert im Programm; MemberAccess loest Member auf.
    Namespace(Rc<Namespace>),
    /// Modul `sprite`: animiertes Sheet-Sprite (Referenz-Typ).
    Sprite(Rc<RefCell<SpriteObj>>),
    /// FILE-Handle (core File-I/O).
    File(Rc<RefCell<DhFile>>),
    /// BUFFER: veraenderliche Bytefolge (WP B). Referenz-Typ wie ARRAY --
    /// uebergibt man ihn an eine SUB, teilen sich beide Seiten die Bytes.
    /// Bewusst KEIN STRING: der ist UTF-8 und kann gar nicht jede Bytefolge
    /// tragen; `LEN` zaehlte dort ausserdem Zeichen, nicht Bytes.
    Buffer(Rc<RefCell<Vec<u8>>>),
    /// Modul `tween`: zeitbasierte Interpolation (Referenz-Typ).
    Tween(Rc<RefCell<TweenObj>>),
    /// Modul `json`: geparstes JSON. Veraenderbar (`JSON_SET_*`/`JSON_APPEND_*`)
    /// und darum ein REFERENZ-Typ wie MAP, ARRAY und BUFFER: `b = a` legt
    /// keine Kopie an, beide Namen zeigen auf dasselbe Dokument. Bis 2026-08
    /// gab es nur Leser, deshalb stand hier "immutable, read-only" -- das war
    /// eine Folge des fehlenden Schreibwegs, keine Entscheidung ueber die
    /// Wertsemantik.
    Json(Rc<RefCell<serde_json::Value>>),
    /// Modul `xml`: ein Knoten des geparsten Baums. NUR LESEND, deshalb
    /// ohne RefCell -- ein `XML_FIND` gibt einen Teilbaum weiter, indem
    /// es den Rc klont; kopiert wird dabei nichts.
    Xml(Rc<crate::xml::Knoten>),
    /// Modul `save`: Save-Container (Version + geordnete Daten).
    Save(Rc<RefCell<SaveHandle>>),
    /// Modul `astar`: Pathfinding-Grid (Referenz-Typ).
    AStar(Rc<RefCell<crate::astar::AStarGrid>>),
    /// Modul `particles`: Partikel-Emitter (Referenz-Typ).
    Particles(Rc<RefCell<ParticleSys>>),
    /// Modul `ecs`: Entity-Component-System-World (Referenz-Typ).
    Ecs(Rc<RefCell<crate::ecs::World>>),
    /// Coroutine-Handle (YIELD). Haelt den suspendierten Frame; die VM treibt
    /// ihn synchron via CORO_RESUME/SEND (kein Thread -- raylib-Main-Thread-
    /// sicher, deterministisch). Siehe `CoroState`.
    Coroutine(Rc<RefCell<CoroState>>),
    /// Modul `tiled`: geladene Tiled-Map (Referenz-Typ, Bulk-Ops mutieren).
    Tiled(Rc<RefCell<crate::tiled::TiledMap>>),
    /// Modul `controller`: Character-Controller (Platformer-Physik).
    CharController(Rc<RefCell<crate::controller::CharController>>),
    /// Modul `physics`: Broadphase-Kollision (PHYSICS_BROAD_*, Referenz-Typ).
    PhysicsBroad(Rc<RefCell<crate::physics::BroadPhase>>),
    /// Modul `physics3d`: Rapier3D-Starrkoerper-Welt (PHYS3D_*, Referenz-Typ).
    #[cfg(feature = "physik")]
    Phys3d(Rc<RefCell<crate::physics3d::Phys3dWorld>>),
    /// Modul `physics2d`: Rapier2D-Starrkoerper-Welt (PHYS2D_*, Referenz-Typ).
    #[cfg(feature = "physik")]
    Phys2d(Rc<RefCell<crate::physics2d::Phys2dWorld>>),
    /// Modul `animfsm`: Animations-State-Machine (ANIM_FSM_*, Referenz-Typ).
    AnimFsm(Rc<RefCell<crate::animfsm::AnimFsmObj>>),
    /// Modul `chart`: Diagramm (CHART_*, Referenz-Typ -- Daten + Stil).
    Chart(Rc<RefCell<crate::chart::ChartObj>>),
    /// Ein getaggtes Handle: die Nummer eines Dings, das ein Modul verwaltet
    /// (PDF, Datenbank, Bild, Widget ...), mit seiner Art (`handle::ARTEN`).
    /// Rechnet und vergleicht wie seine Nummer; siehe `handle.rs`.
    Handle(u16, i64),
}

/// Suspendierter Zustand einer Coroutine. Der Frame (ip/locals/stack/
/// try_handlers) wird beim YIELD hier abgelegt und beim Resume restauriert.
///
/// `fn_ptr` ist ein roher Zeiger auf die `Func` im geladenen Programm. Das ist
/// sound, weil das `Program` die gesamte Laufzeit (Lifetime `'p`) lebt und nach
/// dem Laden immutable ist -- es ueberlebt also alle Coroutinen. So braucht
/// `Value` keinen Lifetime-Parameter.
pub struct CoroState {
    pub fn_ptr: *const Func,
    pub self_obj: Option<Value>,
    pub name: String,
    pub args: Vec<Value>,   // nur bis zum ersten Resume (Parameter-Bindung)
    pub started: bool,
    pub done: bool,
    // Review-Fund: ohne dieses Flag konnte eine Coroutine sich selbst (direkt
    // oder ueber eine Kette anderer Coroutinen) re-entrant per CORO_RESUME
    // wieder aufrufen, waehrend ihr Frame bereits "unterwegs" war (locals/
    // stack per mem::take entleert) -- die verschachtelte Ausfuehrung sah dann
    // einen leeren `locals`-Vec und paniked mit einem Index-Out-of-Bounds statt
    // einen fangbaren Fehler zu werfen.
    pub running: bool,
    pub result: Value,
    // Suspendierter Frame:
    pub locals: Vec<Value>,
    pub stack: Vec<Value>,
    pub ip: usize,
    pub try_handlers: Vec<(usize, usize)>,
}

#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub struct Particle {
    pub x: f64, pub y: f64, pub vx: f64, pub vy: f64,
    pub lifetime: i32, pub age: i32, pub size: i32, pub color: i64,
}

pub struct ParticleSys {
    pub x: f64, pub y: f64,
    pub vx_min: f64, pub vx_max: f64, pub vy_min: f64, pub vy_max: f64,
    pub lifetime_min: i32, pub lifetime_max: i32,
    pub gravity_x: f64, pub gravity_y: f64,
    pub color: i64,
    pub size_min: i32, pub size_max: i32,
    pub fade: bool,
    pub mode: String,
    pub color_end: i64,
    pub has_color_end: bool,
    pub particles: Vec<Particle>,
    /// Was vom Schritt unter einer ganzen ms uebrig blieb (`update_f`) --
    /// sonst lief ein Spiel bei 300 fps (3,33 ms je Bild, gerundet 3) still
    /// 10 % zu langsam (Bericht 2, B1).
    pub rest_ms: f64,
}

impl ParticleSys {
    pub fn new(x: f64, y: f64) -> Self {
        ParticleSys {
            x, y,
            vx_min: -50.0, vx_max: 50.0, vy_min: -100.0, vy_max: -50.0,
            lifetime_min: 500, lifetime_max: 1000,
            gravity_x: 0.0, gravity_y: 200.0,
            rest_ms: 0.0,
            color: 0xFFFFFF,
            size_min: 2, size_max: 4,
            fade: true,
            mode: "circle".to_string(),
            color_end: 0,
            has_color_end: false,
            particles: Vec::new(),
        }
    }

    /// Ein Schritt in ms mit Komma: ganze ms laufen, der Rest wartet auf den
    /// naechsten Schritt.
    pub fn update_f(&mut self, ms: f64) {
        let t = ms + self.rest_ms;
        let ganz = t.floor();
        self.rest_ms = t - ganz;
        self.update(ganz as i32);
    }

    pub fn update(&mut self, dt_ms: i32) {
        if self.particles.is_empty() { return; }
        let dt = dt_ms as f64 / 1000.0;
        for p in self.particles.iter_mut() { p.age += dt_ms; }
        self.particles.retain(|p| p.age < p.lifetime);
        let (gx, gy) = (self.gravity_x, self.gravity_y);
        for p in self.particles.iter_mut() {
            if gx != 0.0 { p.vx += gx * dt; }
            if gy != 0.0 { p.vy += gy * dt; }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
    }
}

pub struct SaveHandle {
    pub version: i64,
    pub data: Vec<(String, Value)>, // Einfuege-Reihenfolge (fuer JSON-Write)
}

impl SaveHandle {
    pub fn get(&self, k: &str) -> Option<&Value> { self.data.iter().find(|(key, _)| key == k).map(|(_, v)| v) }
    pub fn set(&mut self, k: String, v: Value) {
        if let Some(e) = self.data.iter_mut().find(|(key, _)| key == &k) { e.1 = v; } else { self.data.push((k, v)); }
    }
    pub fn remove(&mut self, k: &str) -> bool {
        let vorher = self.data.len();
        self.data.retain(|(key, _)| key != k);
        self.data.len() != vorher
    }
}

/// FILE-Handle. `r`-Modus nutzt BufReader (READLINE/ENDOFFILE), `w`/`a` File.
pub enum FileH {
    Read(std::io::BufReader<std::fs::File>),
    Write(std::fs::File),
    /// Ein Lesestrom, der KEINE Datei ist -- heute die Standardeingabe
    /// (`STDIN()`). Eigene Variante statt `Read`, weil hier `Seek` fehlt:
    /// eine Pipe laesst sich nicht zurueckspulen, und `SEEK`/`TELL` sollen
    /// das auch sagen statt es zu versuchen.
    Strom(Box<dyn std::io::BufRead>),
    Closed,
}

impl DhFile {
    /// Der Lesestrom dieses Handles -- egal ob Datei oder Standardeingabe.
    ///
    /// Ohne diesen Helfer braeuchte jeder Leser (READLINE, READALL$,
    /// ENDOFFILE, READ_BYTES) zwei fast gleiche Zweige, und der naechste
    /// Stromtyp braechte einen dritten. `None` heisst: nicht zum Lesen offen.
    pub fn leser(&mut self) -> Option<&mut dyn std::io::BufRead> {
        match &mut self.h {
            FileH::Read(r) => Some(r),
            FileH::Strom(r) => Some(r.as_mut()),
            _ => None,
        }
    }
}

pub struct DhFile {
    pub path: String,
    pub h: FileH,
    /// Kodierung dieser Datei (aus `OPENFILE(pfad, modus, kodierung)`; ohne
    /// Angabe UTF-8). Gilt fuer READLINE/READALL$/WRITE/WRITELINE.
    pub kod: crate::kodierung::Kodierung,
    /// Wurde aus dieser Datei schon gelesen? Nur beim ALLERERSTEN Lesen darf
    /// ein BOM wegfallen -- taeten wir es bei jeder Zeile, verschwaende
    /// mitten im Text ein echtes (wenn auch seltenes) Zeichen.
    pub am_anfang: bool,
}

pub struct TweenObj {
    pub start: f64,
    pub end: f64,
    pub duration: i64, // ms
    pub easing: String,
    pub start_ms: i64,
    pub paused_at: Option<i64>,
    pub mode: String, // "once" | "loop" | "pingpong"
    /// Eine eigene Kurve (FUNCREF, Lambda, gebundene Methode) statt eines
    /// Namens -- dann ist `easing` "funktion", und TWEEN_VALUE ruft sie in
    /// der VM (`Vm::tween_wert`, Familie 2).
    pub kurve: Option<Value>,
}

/// Zustand eines `sprite`-Objekts (entspricht `_Sprite`).
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub struct SpriteObj {
    pub tex_idx: i64,
    pub frame_w: i32,
    pub frame_h: i32,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub anims: HashMap<String, (i32, i32, f64)>, // name -> (first, last, fps)
    pub current_anim: String,
    pub current_frame: i32,
    pub anim_time_ms: i64,
    pub looping: bool,
    pub finished: bool,
    pub flip_x: bool,
    pub flip_y: bool,
    pub scale_x: f64,
    pub scale_y: f64,
    pub tint: Option<i64>,
    /// Rest unter einer ganzen ms (`update_f`, Bericht 2, B1).
    pub rest_ms: f64,
}

impl SpriteObj {
    pub fn new(tex_idx: i64, frame_w: i32, frame_h: i32) -> Self {
        SpriteObj {
            tex_idx, frame_w, frame_h,
            x: 0.0, y: 0.0, vx: 0.0, vy: 0.0,
            anims: HashMap::new(),
            current_anim: String::new(),
            current_frame: 0,
            anim_time_ms: 0,
            looping: true,
            finished: false,
            flip_x: false, flip_y: false,
            scale_x: 1.0, scale_y: 1.0,
            tint: None,
            rest_ms: 0.0,
        }
    }

    /// Ein Schritt in ms mit Komma (wie `ParticleSys::update_f`).
    pub fn update_f(&mut self, ms: f64) {
        let t = ms + self.rest_ms;
        let ganz = t.floor();
        self.rest_ms = t - ganz;
        self.update(ganz as i64);
    }

    pub fn play(&mut self, name: &str, looping: bool) -> Result<(), String> {
        let &(first, _, _) = self.anims.get(name).ok_or_else(|| {
            let mut keys: Vec<&String> = self.anims.keys().collect();
            keys.sort();
            let avail: Vec<&str> = keys.iter().map(|s| s.as_str()).collect();
            format!("SPRITE: unbekannte Animation '{}' (definiert: {})", name,
                if avail.is_empty() { "keine".to_string() } else { avail.join(", ") })
        })?;
        if name == self.current_anim && self.looping == looping && !self.finished {
            return Ok(()); // idempotent
        }
        self.current_anim = name.to_string();
        self.current_frame = first;
        self.anim_time_ms = 0;
        self.looping = looping;
        self.finished = false;
        Ok(())
    }

    pub fn update(&mut self, dt_ms: i64) {
        let dt = dt_ms as f64 / 1000.0;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if self.current_anim.is_empty() || self.finished {
            return;
        }
        let (first, last, fps) = self.anims[&self.current_anim];
        if fps <= 0.0 {
            return;
        }
        self.anim_time_ms += dt_ms;
        let frame_duration = 1000.0 / fps;
        let elapsed = (self.anim_time_ms as f64 / frame_duration) as i64;
        let n = (last - first + 1) as i64;
        if self.looping {
            self.current_frame = first + (elapsed.rem_euclid(n)) as i32;
        } else if elapsed >= n {
            self.current_frame = last;
            self.finished = true;
        } else {
            self.current_frame = first + elapsed as i32;
        }
    }
}

pub struct Namespace {
    pub name: String,
    pub members: FxHashMap<String, Value>, // key = lower-case Member-Name
}

/// Element-Backing eines DhArray. ARRAY OF INTEGER/FLOAT speichern rohe
/// i64/f64 (dicht, cache-freundlich, kein Enum-Tag pro Element) -- alle
/// anderen Element-Typen generische Values. Entspricht dem
/// array.array('q'/'d')-Backing der frueheren Python-Referenz (daher gilt
/// weiter das dokumentierte 64-bit-Limit fuer INTEGER-Arrays).
///
/// `set`/`push`/`insert` erwarten bereits auf den Element-Typ gecoercte
/// Werte; bei einem (eigentlich unmoeglichen) Backing-Mismatch wird das
/// Backing defensiv zu `Val` promotet statt falsch zu speichern.
#[derive(Clone)]
pub enum Cells {
    Int(Vec<i64>),
    Float(Vec<f64>),
    Val(Vec<Value>),
}

impl Cells {
    pub fn len(&self) -> usize {
        match self { Cells::Int(v) => v.len(), Cells::Float(v) => v.len(), Cells::Val(v) => v.len() }
    }
    pub fn is_empty(&self) -> bool { self.len() == 0 }

    /// Element als Value (Index muss gueltig sein -- wie frueher `values[i]`).
    pub fn get(&self, i: usize) -> Value {
        match self {
            Cells::Int(v) => Value::Int(v[i]),
            Cells::Float(v) => Value::Float(v[i]),
            Cells::Val(v) => v[i].clone(),
        }
    }

    /// Backing zu Val(Vec<Value>) umwandeln (defensiver Mismatch-Ausweg).
    fn promote(&mut self) {
        let vals: Vec<Value> = match self {
            Cells::Int(v) => v.iter().map(|&x| Value::Int(x)).collect(),
            Cells::Float(v) => v.iter().map(|&x| Value::Float(x)).collect(),
            Cells::Val(_) => return,
        };
        *self = Cells::Val(vals);
    }

    pub fn set(&mut self, i: usize, v: Value) {
        match (&mut *self, v) {
            (Cells::Int(vec), Value::Int(x)) => vec[i] = x,
            (Cells::Int(vec), Value::Float(x)) if x.fract() == 0.0 => vec[i] = x as i64,
            (Cells::Float(vec), Value::Float(x)) => vec[i] = x,
            (Cells::Float(vec), Value::Int(x)) => vec[i] = x as f64,
            (Cells::Val(vec), v) => vec[i] = v,
            (_, v) => { self.promote(); self.set(i, v); }
        }
    }

    pub fn push(&mut self, v: Value) {
        match (&mut *self, v) {
            (Cells::Int(vec), Value::Int(x)) => vec.push(x),
            (Cells::Int(vec), Value::Float(x)) if x.fract() == 0.0 => vec.push(x as i64),
            (Cells::Float(vec), Value::Float(x)) => vec.push(x),
            (Cells::Float(vec), Value::Int(x)) => vec.push(x as f64),
            (Cells::Val(vec), v) => vec.push(v),
            (_, v) => { self.promote(); self.push(v); }
        }
    }

    pub fn pop(&mut self) -> Option<Value> {
        match self {
            Cells::Int(v) => v.pop().map(Value::Int),
            Cells::Float(v) => v.pop().map(Value::Float),
            Cells::Val(v) => v.pop(),
        }
    }

    pub fn insert(&mut self, i: usize, v: Value) {
        match (&mut *self, v) {
            (Cells::Int(vec), Value::Int(x)) => vec.insert(i, x),
            (Cells::Int(vec), Value::Float(x)) if x.fract() == 0.0 => vec.insert(i, x as i64),
            (Cells::Float(vec), Value::Float(x)) => vec.insert(i, x),
            (Cells::Float(vec), Value::Int(x)) => vec.insert(i, x as f64),
            (Cells::Val(vec), v) => vec.insert(i, v),
            (_, v) => { self.promote(); self.insert(i, v); }
        }
    }

    pub fn remove(&mut self, i: usize) -> Value {
        match self {
            Cells::Int(v) => Value::Int(v.remove(i)),
            Cells::Float(v) => Value::Float(v.remove(i)),
            Cells::Val(v) => v.remove(i),
        }
    }

    pub fn truncate(&mut self, n: usize) {
        match self { Cells::Int(v) => v.truncate(n), Cells::Float(v) => v.truncate(n), Cells::Val(v) => v.truncate(n) }
    }
    pub fn swap(&mut self, i: usize, j: usize) {
        match self { Cells::Int(v) => v.swap(i, j), Cells::Float(v) => v.swap(i, j), Cells::Val(v) => v.swap(i, j) }
    }
    pub fn reverse(&mut self) {
        match self { Cells::Int(v) => v.reverse(), Cells::Float(v) => v.reverse(), Cells::Val(v) => v.reverse() }
    }

    /// Teil-Kopie [a..b) als neues Backing (Slicing).
    pub fn slice(&self, a: usize, b: usize) -> Cells {
        match self {
            Cells::Int(v) => Cells::Int(v[a..b].to_vec()),
            Cells::Float(v) => Cells::Float(v[a..b].to_vec()),
            Cells::Val(v) => Cells::Val(v[a..b].to_vec()),
        }
    }

    /// Alle Elemente als Vec<Value> (fuer Tupel-Konversionen etc.).
    pub fn to_values(&self) -> Vec<Value> {
        match self {
            Cells::Int(v) => v.iter().map(|&x| Value::Int(x)).collect(),
            Cells::Float(v) => v.iter().map(|&x| Value::Float(x)).collect(),
            Cells::Val(v) => v.clone(),
        }
    }

    /// Iterator ueber Elemente als (konstruierte) Values.
    pub fn iter(&self) -> CellsIter<'_> { CellsIter { cells: self, i: 0 } }

    // Typisierte Direkt-Zugriffe fuer Bulk-Fast-Paths (weitere Varianten
    // bei Bedarf ergaenzen -- Konsumenten matchen sonst direkt auf Cells).
    #[cfg_attr(not(feature = "graphics"), allow(dead_code))]
    pub fn as_ints(&self) -> Option<&[i64]> { if let Cells::Int(v) = self { Some(v) } else { None } }
    #[cfg_attr(not(feature = "graphics"), allow(dead_code))]
    pub fn as_vals(&self) -> Option<&[Value]> { if let Cells::Val(v) = self { Some(v) } else { None } }
}

pub struct CellsIter<'a> { cells: &'a Cells, i: usize }
impl<'a> Iterator for CellsIter<'a> {
    type Item = Value;
    fn next(&mut self) -> Option<Value> {
        if self.i >= self.cells.len() { return None; }
        let v = self.cells.get(self.i);
        self.i += 1;
        Some(v)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let rest = self.cells.len() - self.i;
        (rest, Some(rest))
    }
}

/// Mehrdimensionales, homogen getyptes Array (entspricht `_GBArray`).
pub struct DhArray {
    pub element_type: String,
    pub dims: Vec<i64>,
    pub strides: Vec<i64>,
    pub cells: Cells,
    /// Untergrenze je Dimension (`DIM a[1 TO 31]`). LEER heisst: alle 0 --
    /// so bleibt jedes Feld ohne eigene Grenze, was es war, und die schnellen
    /// Wege (VM-Abkuerzung, Maschinencode) fragen nur `is_empty()`.
    pub unten: Vec<i64>,
}

impl DhArray {
    pub fn new(element_type: String, dims: Vec<i64>, default: impl Fn() -> Value) -> Self {
        let mut strides = vec![0i64; dims.len()];
        let mut acc = 1i64;
        for k in (0..dims.len()).rev() {
            strides[k] = acc;
            acc *= dims[k];
        }
        let total = if dims.is_empty() { 0 } else { acc as usize };
        let cells = match element_type.as_str() {
            "integer" => Cells::Int(vec![0i64; total]),
            "float" => Cells::Float(vec![0.0f64; total]),
            _ => Cells::Val((0..total).map(|_| default()).collect()),
        };
        DhArray { element_type, dims, strides, cells, unten: Vec::new() }
    }

    /// Dieselben Grenzen setzen; lauter Nullen bleiben ein leeres `unten`.
    pub fn mit_unten(mut self, unten: Vec<i64>) -> Self {
        self.unten = if unten.iter().all(|&u| u == 0) { Vec::new() } else { unten };
        self
    }

    /// Untergrenze der Dimension `k` (ab 0 gezaehlt).
    pub fn unten_von(&self, k: usize) -> i64 {
        self.unten.get(k).copied().unwrap_or(0)
    }

    /// Flacher Index mit Bounds-Check (entspricht `_GBArray.flat_index`).
    pub fn flat_index(&self, indices: &[i64]) -> Result<usize, String> {
        if indices.len() != self.dims.len() {
            return Err(format!(
                "Array hat {} Dimension(en), erhalten {} Index/-e",
                self.dims.len(), indices.len()
            ));
        }
        let mut flat = 0i64;
        for (k, &idx) in indices.iter().enumerate() {
            let lo = self.unten_von(k);
            let rel = idx.wrapping_sub(lo);
            if rel < 0 || rel >= self.dims[k] {
                // Genau EINS zu weit ist fast immer die Zaehlung von 1 aus
                // (oder `FOR i = 1 TO LEN(a)`). Der Satz steht nur dann da --
                // bei Index 99 in einem Feld mit 3 Plaetzen hilft er nicht,
                // und bei einem Feld mit eigener Untergrenze waere er falsch.
                // Leer: kein Bereich und kein Hinweis -- bis 2026.54 hiess das
                // „ausserhalb [0..-1] ... DIM a[0] hat a[0] bis a[-1]“ (E5).
                if self.dims[k] == 0 {
                    return Err(format!("Index {} gibt es nicht -- das Feld ist leer", idx));
                }
                let ab_null = if lo == 0 && idx == self.dims[k] {
                    format!(" -- Felder zaehlen ab 0: DIM a[{}] hat a[0] bis a[{}]",
                            self.dims[k], self.dims[k] - 1)
                } else { String::new() };
                // Die Dimension zaehlt ab 1, wie man sie liest: `a[x, y]`
                // hat x in der ersten und y in der zweiten.
                let dim = if self.dims.len() > 1 { format!(" in Dimension {}", k + 1) } else { String::new() };
                return Err(format!(
                    "Index {} ausserhalb [{}..{}]{}{}",
                    idx, lo, lo + self.dims[k] - 1, dim, ab_null
                ));
            }
            flat += rel * self.strides[k];
        }
        Ok(flat as usize)
    }
}

/// Map mit STRING-Keys und erhaltener Einfuege-Reihenfolge.
///
/// Ueber `indexmap` (M4 Schritt 21): eine dichte Liste der Eintraege in
/// Einfuege-Reihenfolge (MAPKEYS/MAPVALUES/MAPITEMS und die JSON-Ausgabe
/// verlassen sich darauf) plus eine Hashtabelle, die nur POSITIONEN haelt --
/// derselbe Aufbau wie Pythons `dict`. Vorher standen hier eine eigene
/// `Vec<(String, Value)>` und ein `HashMap<String, usize>` daneben: jeder
/// Schluessel lag zweimal im Speicher und wurde beim Einfuegen zweimal
/// gehasht, und Loeschen baute den ganzen Index neu auf. Gehasht wird mit
/// foldhash und zufaelligem Startwert (Schluessel koennen von aussen kommen).
///
/// GEMESSEN, warum das noetig war: mit blosser linearer Suche kostete eine
/// Map mit 5 000 Eintraegen 16 ms zum Fuellen, mit 10 000 schon 75 ms und mit
/// 20 000 dann 224 ms -- sauber quadratisch. Der Kommentar davor sagte "DH-Maps
/// sind klein"; das stimmt fuer Spielstaende, aber nicht fuer eine Sprache, mit
/// der man auch Daten verarbeiten koennen soll.
///
/// `eintraege` ist ABSICHTLICH privat. Vorher war es `pub`, und `MAPCLEAR`
/// griff direkt darauf zu -- mit einem Index daneben waere genau das die
/// Stelle, an der beide still auseinanderlaufen.
pub struct DhMap {
    pub value_type: String,
    eintraege: indexmap::IndexMap<String, Value, foldhash::fast::RandomState>,
    /// Elementart, wenn die Map als MENGE benutzt wird (`SET_*`): `'i'` oder
    /// `'s'`, gesetzt von der ersten Aufnahme.
    ///
    /// Schluessel sind immer Zeichenketten -- ohne diese Merkung fielen
    /// `SET_ADD(m, 5)` und `SET_ADD(m, "5")` auf denselben Eintrag, und die
    /// Menge haette danach ein Element statt zwei. Statt das hinzunehmen legt
    /// die erste Aufnahme die Art fest; jede spaetere Abweichung meldet einen
    /// Fehler. Nebenbei weiss `SET_ITEMS` dadurch, ob es Zahlen oder Texte
    /// zurueckgeben muss.
    set_art: Option<char>,
}

impl DhMap {
    pub fn new(value_type: String) -> Self {
        DhMap { value_type, eintraege: indexmap::IndexMap::default(), set_art: None }
    }

    /// Elementart der Menge (None = noch leer bzw. nie als Menge benutzt).
    pub fn set_art(&self) -> Option<char> { self.set_art }

    /// Elementart festlegen oder pruefen. Fehler, wenn sie schon anders ist.
    pub fn set_art_pruefen(&mut self, art: char, fn_: &str) -> Result<(), String> {
        match self.set_art {
            None => { self.set_art = Some(art); Ok(()) }
            Some(a) if a == art => Ok(()),
            Some(a) => Err(format!(
                "{}: diese Menge enthaelt {}, hier kam {}. Eine Menge fuehrt \
                 eine Elementart -- die erste Aufnahme legt sie fest.",
                fn_, if a == 'i' { "Zahlen" } else { "Texte" },
                if art == 'i' { "eine Zahl" } else { "ein Text" })),
        }
    }

    /// Eintraege in Einfuege-Reihenfolge, nur lesend.
    pub fn entries(&self) -> &indexmap::map::Slice<String, Value> { self.eintraege.as_slice() }

    pub fn len(&self) -> usize { self.eintraege.len() }

    pub fn get(&self, k: &str) -> Option<&Value> { self.eintraege.get(k) }

    /// Der Platz eines vorhandenen Eintrags (Anhaengen an Ort und Stelle,
    /// `vm::index_anhaengen`). Die Reihenfolge bleibt.
    pub fn get_mut(&mut self, k: &str) -> Option<&mut Value> { self.eintraege.get_mut(k) }

    /// Ein vorhandener Schluessel behaelt seinen Platz in der Reihenfolge.
    pub fn put(&mut self, k: String, v: Value) { self.eintraege.insert(k, v); }

    /// Wie `put`, legt den Schluessel aber nur an, wenn er neu ist -- beim
    /// Ueberschreiben kein Speicher (MAPPUT, M4 Schritt 20).
    pub fn put_str(&mut self, k: &str, v: Value) {
        match self.eintraege.get_mut(k) {
            Some(alt) => *alt = v,
            None => { self.eintraege.insert(k.to_string(), v); }
        }
    }

    /// Loeschen behaelt die Reihenfolge (`shift_remove`): die Eintraege
    /// dahinter ruecken auf. O(n), aber als Verschieben im Speicher statt wie
    /// vorher mit neu aufgebautem Index.
    pub fn remove(&mut self, k: &str) -> bool { self.eintraege.shift_remove(k).is_some() }

    pub fn clear(&mut self) {
        self.eintraege.clear();
        // Mit dem letzten Element geht auch die Elementart -- sonst koennte
        // eine geleerte Menge nie die Art wechseln.
        self.set_art = None;
    }
}

/// Instanz einer User-Klasse/Struct.
pub struct Instance {
    pub class_name: Rc<str>,
    /// Die Lage der Felder: gehoert der Klasse, jede Instanz haelt nur einen
    /// Verweis (siehe `Layout`).
    pub layout: Rc<Layout>,
    /// Die Werte in der Reihenfolge von `layout` -- Feld k ist `fields[k]`.
    pub fields: Vec<Value>,
}

/// Feste Lage der Felder einer Klasse (M4, docs/intern/entwurf-maschinencode.md):
/// Name -> Platz und je Platz der Typ. Einmal beim Laden gerechnet
/// (`model::programm_bauen`), Vorfahren zuerst; ein Feld, das eine
/// Unterklasse noch einmal deklariert, bleibt auf dem Platz der Vorfahrin
/// und nimmt den Typ der Unterklasse (so verhielt sich die Hash-Ablage
/// davor). Die Befehle `obj.x` merken sich (Lage, Platz) ihres letzten
/// Treffers (`Instr::feld`) -- dieselbe Klasse findet ihr Feld ohne Suche.
#[derive(Default, Debug)]
pub struct Layout {
    pub index: FxHashMap<String, u32>,
    pub typen: Vec<String>,
    /// Die Klasse selbst und ihre Vorfahren, innen zuerst -- fuer die
    /// Pruefung einer Zuweisung an eine Variable vom Typ einer Klasse.
    pub vorfahren: Vec<String>,
}

/// Inhalt, der beim Abbau weitere Objekte nach sich ziehen kann. Niemand liest ihn
/// -- er wartet hier nur auf seine Freigabe.
#[allow(dead_code)]
enum Rest {
    Werte(Vec<Value>),
    Eintraege(indexmap::IndexMap<String, Value, foldhash::fast::RandomState>),
}

thread_local! {
    static ABBAU_TIEFE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static ABBAU_WARTET: RefCell<Vec<Rest>> = const { RefCell::new(Vec::new()) };
}

/// So tief baut Rust verkettete Objekte ineinander ab, dann wird gesammelt.
const ABBAU_GRENZE: u32 = 200;

/// Den Inhalt eines Objekts, Feldes oder einer Map freigeben, ohne den Stapel
/// zu sprengen: eine Kette (`knoten.naechster`) gibt sonst je Glied einen
/// Aufruf tiefer frei, und eine Million Glieder beendeten das Programm. Ab
/// `ABBAU_GRENZE` wartet der Rest, bis die aeusserste Ebene ihn abholt.
fn abbauen(rest: Rest) {
    let tiefe = ABBAU_TIEFE.get();
    if tiefe >= ABBAU_GRENZE {
        // Beim Ende des Threads kann die Liste schon weg sein; dann faellt
        // `rest` mit der Closure und wird wie frueher abgebaut.
        let _ = ABBAU_WARTET.try_with(move |w| w.borrow_mut().push(rest));
        return;
    }
    ABBAU_TIEFE.set(tiefe + 1);
    drop(rest);
    if tiefe == 0 {
        while let Ok(Some(r)) = ABBAU_WARTET.try_with(|w| w.borrow_mut().pop()) { drop(r); }
    }
    ABBAU_TIEFE.set(tiefe);
}

impl Drop for Instance {
    fn drop(&mut self) {
        if !self.fields.is_empty() { abbauen(Rest::Werte(std::mem::take(&mut self.fields))); }
    }
}
impl Drop for DhArray {
    fn drop(&mut self) {
        if let Cells::Val(v) = &mut self.cells {
            if !v.is_empty() { abbauen(Rest::Werte(std::mem::take(v))); }
        }
    }
}
impl Drop for DhMap {
    fn drop(&mut self) {
        if !self.eintraege.is_empty() { abbauen(Rest::Eintraege(std::mem::take(&mut self.eintraege))); }
    }
}

/// Stabil sortieren mit einem Vergleich, dem nichts zu glauben ist: er darf
/// scheitern (dann endet das Sortieren sofort) und sich widersprechen. Rusts
/// `sort_by` bricht bei einem Vergleich ohne feste Ordnung ab -- der Mischtrick
/// `SORT(a, FUNCTION(x, y) RND_INT(3) - 1)` war so ein "interner Fehler".
pub fn stabil_sortieren<T, E>(werte: Vec<T>, mut vergleich: impl FnMut(&T, &T) -> Result<std::cmp::Ordering, E>) -> Result<Vec<T>, E> {
    use std::cmp::Ordering::Greater;
    let n = werte.len();
    let mut lage: Vec<usize> = (0..n).collect();
    let mut neu: Vec<usize> = Vec::with_capacity(n);
    // Kurze Laeufe durch Einfuegen von rechts: jeder Vergleich ist ein Aufruf
    // von Drachenhauch-Code, und so sind es bei kleinen und bei schon
    // sortierten Feldern die wenigsten.
    let mut breite = 8;
    for lauf in lage.chunks_mut(breite) {
        for k in 1..lauf.len() {
            let mut j = k;
            while j > 0 && vergleich(&werte[lauf[j - 1]], &werte[lauf[j]])? == Greater {
                lauf.swap(j - 1, j);
                j -= 1;
            }
        }
    }
    while breite < n {
        neu.clear();
        for links in (0..n).step_by(2 * breite) {
            let mitte = (links + breite).min(n);
            let ende = (mitte + breite).min(n);
            let (mut i, mut j) = (links, mitte);
            // Schon in Reihenfolge: ein Vergleich statt eines ganzen Laufs.
            if mitte < ende && vergleich(&werte[lage[mitte - 1]], &werte[lage[mitte]])? == Greater {
                while i < mitte && j < ende {
                    if vergleich(&werte[lage[i]], &werte[lage[j]])? == Greater { neu.push(lage[j]); j += 1; }
                    else { neu.push(lage[i]); i += 1; }
                }
            }
            neu.extend_from_slice(&lage[i..mitte]);
            neu.extend_from_slice(&lage[j..ende]);
        }
        std::mem::swap(&mut lage, &mut neu);
        breite *= 2;
    }
    let mut plaetze: Vec<Option<T>> = werte.into_iter().map(Some).collect();
    Ok(lage.into_iter().filter_map(|k| plaetze[k].take()).collect())
}

impl Instance {
    /// Platz eines Feldes (None = gibt es nicht).
    pub fn platz(&self, name: &str) -> Option<usize> {
        self.layout.index.get(name).map(|&i| i as usize)
    }
}

thread_local! {
    /// Die Klassen (und STRUCTs) des laufenden Programms, gesetzt in
    /// `Vm::new`. `coerce` ist eine freie Funktion und kennt das Programm
    /// nicht; ohne das Verzeichnis liesse sich ein Typname wie `tier` nicht
    /// von einem Modul-Typ wie `image` unterscheiden.
    ///
    /// Je Klasse ihre Vorfahren (innen zuerst, ohne sie selbst) -- fuer ein
    /// Feld, das an ein Feld der Vorfahrin geht (`coerce_array`).
    static KLASSEN: std::cell::RefCell<rustc_hash::FxHashMap<String, Vec<String>>> =
        std::cell::RefCell::new(Default::default());
    /// Welche Eintraege in KLASSEN Schnittstellen sind (`INTERFACE`) -- nur
    /// fuer den Wortlaut der Meldung.
    static SCHNITTSTELLEN: std::cell::RefCell<rustc_hash::FxHashSet<String>> =
        std::cell::RefCell::new(Default::default());
}

pub(crate) fn schnittstellen_setzen<'a, I: IntoIterator<Item = &'a String>>(namen: I) {
    SCHNITTSTELLEN.with(|s| {
        let mut s = s.borrow_mut();
        s.clear();
        s.extend(namen.into_iter().cloned());
    });
}

pub(crate) fn ist_schnittstelle(name: &str) -> bool {
    SCHNITTSTELLEN.with(|s| s.borrow().contains(name))
}

pub(crate) fn klassen_setzen<'a, I: IntoIterator<Item = (&'a String, &'a [String])>>(klassen: I) {
    KLASSEN.with(|k| {
        let mut k = k.borrow_mut();
        k.clear();
        k.extend(klassen.into_iter().map(|(n, v)| (n.clone(), v.iter().filter(|x| *x != n).cloned().collect())));
    });
}

pub(crate) fn ist_klasse(name: &str) -> bool {
    KLASSEN.with(|k| k.borrow().contains_key(name))
}

/// Stammt die Klasse `kind` von `basis` ab (und ist nicht dieselbe)?
pub(crate) fn klasse_erbt(kind: &str, basis: &str) -> bool {
    KLASSEN.with(|k| k.borrow().get(kind).is_some_and(|v| v.iter().any(|x| x == basis)))
}

/// Darf `value` in einen Platz vom Typ `target`? Fuer alles, was keine Klasse
/// ist, sagt diese Pruefung nichts (Ok). Eine Klasse nimmt NIL und Instanzen
/// ihrer selbst oder einer Unterklasse.
///
/// Bis 2026-10-22 reichte `coerce` Klassen ungeprueft durch: eine Variable
/// `AS Tier` nahm ein `Auto` und eine Parameter `AS Datei` die Zahl 5, und
/// der Fehler kam erst beim ersten Methodenaufruf, weit weg von der Stelle
/// (docs/intern/entwurf-schnittstellen.md, Weg B).
/// Ist `target` (klein, wie im Typ-String) ein Typ, dessen Werte echte
/// Werte sind (keine Handle-Nummer)? Dann sein Name, so wie
/// `Value::type_name` ihn nennt. Aus der Typtafel (`typtafel::TYPEN`).
pub(crate) fn wert_typ(target: &str) -> Option<&'static str> {
    crate::typtafel::typ(target).filter(|t| t.art == crate::typtafel::Art::Wert).map(|t| t.name)
}

pub(crate) fn klasse_pruefen(value: &Value, target: &str, ctx: &str) -> Result<(), String> {
    let ist = match value {
        Value::Nil => return Ok(()),
        Value::Instance(rc) => {
            // Haelt jemand das Objekt gerade zum Schreiben (ein Feld bekommt
            // sein eigenes Objekt, `k.naechster = k`), laesst sich die Klasse
            // nicht lesen -- dann lieber ungeprueft als ein Absturz. Die
            // Stellen in vm.rs geben die Sperre vor `coerce` ab.
            let Ok(i) = rc.try_borrow() else { return Ok(()) };
            if i.class_name.as_ref() == target || i.layout.vorfahren.iter().any(|v| v == target) {
                return Ok(());
            }
            crate::namensraum::lesbar_text(&i.class_name.to_uppercase())
        }
        v => v.type_name().to_string(),
    };
    // Ein Modultyp, der ein echter Wert ist (VEC2, JSON_HANDLE, SPRITE ...),
    // nimmt nur seinesgleichen. Bis 2026.53 ging `DIM j AS JSON_HANDLE = 5`
    // durch, und der Fehler kam erst beim naechsten JSON-Befehl. Typen mit
    // Handle-Nummer (IMAGE, PDF, GUI_WIDGET ...) bleiben bei INTEGER.
    if let Some(soll) = wert_typ(target) {
        if value.type_name() == soll { return Ok(()); }
        return Err(format!("{}: erwartet {}, erhalten {}", ctx, soll, ist));
    }
    if !ist_klasse(target) { return Ok(()); }
    let soll = crate::namensraum::lesbar_text(&target.to_uppercase());
    if ist_schnittstelle(target) {
        return Err(format!("{}: erwartet {} (eine Klasse mit IMPLEMENTS {}), erhalten {}", ctx, soll, soll, ist));
    }
    Err(format!("{}: erwartet {} (oder eine Unterklasse), erhalten {}", ctx, soll, ist))
}

/// Ein gespeicherter Rueckruf, wie ihn `gui` und `timer` fuehren.
///
/// Warum nicht einfach ein `Value`: `gui.rs` schreibt den Handler-NAMEN in
/// die `.dhform`-Datei (der Form-Designer liest ihn dort wieder). Der Name
/// muss also erhalten bleiben, auch wenn zusaetzlich ein Empfaenger
/// mitgefuehrt wird. Darum beides nebeneinander statt einem Wert, aus dem
/// man den Namen erst wieder herauspulen muesste.
///
/// `empfaenger = None` ist eine freie Funktion, `Some(instanz)` eine
/// gebundene Methode.
#[derive(Clone)]
pub struct Rueckruf {
    pub name: Rc<str>,
    pub empfaenger: Option<Value>,
    /// Die kopierten Locals eines Lambdas -- sie kommen beim Aufruf VOR die
    /// Argumente. Leer bei FUNCREF und gebundener Methode.
    pub vorab: Vec<Value>,
}

impl Rueckruf {
    /// Aus dem Wert bauen, den ein Builtin als Rueckruf-Argument bekommen hat.
    /// `None`, wenn es weder FUNCREF noch gebundene Methode ist.
    pub fn aus_wert(v: &Value) -> Option<Rueckruf> {
        match v {
            Value::FuncRef(n) => Some(Rueckruf { name: n.clone(), empfaenger: None, vorab: Vec::new() }),
            Value::BoundMethod(b) =>
                Some(Rueckruf { name: b.1.clone(), empfaenger: Some(b.0.clone()), vorab: Vec::new() }),
            Value::Closure(c) => Some(Rueckruf { name: c.0.clone(), empfaenger: None, vorab: c.1.clone() }),
            _ => None,
        }
    }

    /// Nur fuer das Wiederherstellen aus einer Datei (dort steht bloss ein Name).
    #[cfg_attr(not(feature = "graphics"), allow(dead_code))]
    pub fn benannt(name: &str) -> Rueckruf {
        Rueckruf { name: Rc::from(name), empfaenger: None, vorab: Vec::new() }
    }

    /// Ist der Rueckruf an eine Instanz gebunden? Solche lassen sich nicht in
    /// eine `.dhform` schreiben -- die Instanz gibt es beim Laden nicht.
    ///
    /// Ebenso ein Lambda: sein Name (`__lambda_3`) haengt an der Stelle im
    /// Quelltext und verschiebt sich mit jeder Aenderung davor -- in einer
    /// Datei zeigte er bald auf ein anderes Lambda.
    #[cfg_attr(not(feature = "graphics"), allow(dead_code))]
    pub fn ist_gebunden(&self) -> bool {
        self.empfaenger.is_some() || !self.vorab.is_empty() || self.name.starts_with("__lambda_")
    }
}

impl Value {
    pub fn fmt(&self) -> String {
        match self {
            Value::Nil => "NIL".to_string(),
            Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            Value::Int(i) | Value::Handle(_, i) => i.to_string(),
            Value::Float(f) => fmt_float(*f),
            Value::Str(s) => s.to_string(),
            Value::Tuple(items) => {
                let inner: Vec<String> = items.iter().map(|x| x.fmt()).collect();
                format!("({})", inner.join(", "))
            }
            Value::FuncRef(name) => format!("<FUNCREF {}>", name),
            Value::BoundMethod(b) => match &b.0 {
                Value::Instance(i) => format!("<FUNCREF {}.{}>", i.borrow().class_name, b.1),
                other => format!("<FUNCREF {}.{}>", other.type_name(), b.1),
            },
            Value::Closure(_) => "<FUNCREF lambda>".to_string(),
            Value::CompMarker => "<COMP-MARKER>".to_string(),
            Value::Array(a) => {
                let a = a.borrow();
                // Mit eigener Untergrenze steht die Dimension wie im DIM da.
                let shape = a.dims.iter().enumerate().map(|(k, d)| match a.unten.get(k) {
                    Some(&lo) if lo != 0 => format!("{} TO {}", lo, lo + d - 1),
                    _ => d.to_string(),
                }).collect::<Vec<_>>().join(",");
                format!("<ARRAY[{}] OF {}>", shape, a.element_type.to_uppercase())
            }
            Value::Map(m) => {
                let m = m.borrow();
                format!("<MAP[{}] OF {}>", m.len(), m.value_type.to_uppercase())
            }
            Value::Instance(i) => format!("<{}>", i.borrow().class_name),
            Value::Vec2(x, y) => format!("Vec2({}, {})", fmt_float(*x), fmt_float(*y)),
            Value::Geld(w) => crate::geld::anzeige(*w),
            Value::Vec3(x, y, z) =>
                format!("Vec3({}, {}, {})", fmt_float(*x as f64), fmt_float(*y as f64), fmt_float(*z as f64)),
            Value::Vec4(x, y, z, w) =>
                format!("Vec4({}, {}, {}, {})", fmt_float(*x as f64), fmt_float(*y as f64), fmt_float(*z as f64), fmt_float(*w as f64)),
            Value::Quat(x, y, z, w) =>
                format!("Quat({}, {}, {}, {})", fmt_float(*x as f64), fmt_float(*y as f64), fmt_float(*z as f64), fmt_float(*w as f64)),
            Value::Mat4(m) => {
                let parts: Vec<String> = m.iter().map(|v| fmt_float(*v as f64)).collect();
                format!("Mat4[{}]", parts.join(", "))
            }
            Value::Namespace(ns) => format!("<NAMESPACE {}>", ns.name),
            Value::Sprite(s) => {
                let s = s.borrow();
                format!("<SPRITE @({:.0},{:.0}) frame={} anim='{}'>", s.x, s.y, s.current_frame, s.current_anim)
            }
            Value::File(f) => format!("<FILE {}>", f.borrow().path),
            // Bewusst nur die Laenge, nicht der Inhalt: ein `PRINT puffer`
            // duerfte sonst megabyteweise Bytes in die Konsole kippen. Wer die
            // Bytes sehen will, nimmt BUFFER_TO_HEX$.
            Value::Buffer(b) => format!("<BUFFER {} Bytes>", b.borrow().len()),
            Value::Tween(t) => { let t = t.borrow(); format!("<Tween {}->{} {}ms {} {}>", t.start, t.end, t.duration, t.easing, t.mode) }
            // Wie bei BUFFER und JSON: eine kurze Kennzeichnung, nicht
            // der ganze Baum -- `PRINT knoten` soll eine Zeile bleiben.
            Value::Xml(k) => format!("<{} mit {} Kind(ern)>", k.name, k.anzahl_kinder()),
            Value::Json(j) => {
                let s = serde_json::to_string(&*j.borrow()).unwrap_or_default();
                // Review-Fund: `&s[..37]` ist ein BYTE-Slice -- bei einem
                // Mehrbyte-Zeichen (Umlaute etc.) genau an Position 37 paniked
                // das mit "byte index 37 is not a char boundary" (reproduzierbar
                // allein durch `PRINT JSON_PARSE(...)` mit passendem Inhalt).
                // char-basiertes take() ist immer eine gueltige Grenze.
                let short = if s.chars().count() <= 40 { s }
                    else { format!("{}...", s.chars().take(37).collect::<String>()) };
                format!("<JSON {}>", short)
            }
            Value::Save(s) => { let s = s.borrow(); format!("<Save v{} keys={}>", s.version, s.data.len()) }
            Value::AStar(g) => { let g = g.borrow(); format!("<AStar {}x{}>", g.w, g.h) }
            Value::Particles(p) => format!("<ParticleSystem {} particles>", p.borrow().particles.len()),
            Value::Chart(c) => { let c = c.borrow(); format!("<CHART {} {} Reihen, {} Punkte>", c.kind.name(), c.series.len(), c.labels.len()) }
            Value::Ecs(w) => format!("<ECS_WORLD entities={}>", w.borrow().count()),
            Value::Coroutine(c) => format!("<COROUTINE {}>", c.borrow().name),
            Value::Tiled(m) => {
                let m = m.borrow();
                format!("<TILED_MAP {}x{} tiles, {} layers>", m.width, m.height, m.layers.len())
            }
            Value::CharController(c) => {
                let c = c.borrow();
                format!(
                    "<CHAR_CONTROLLER pos=({:.1}, {:.1}) vel=({:.1}, {:.1}) ground={}>",
                    c.x, c.y, c.vx, c.vy, if c.on_ground { "True" } else { "False" }
                )
            }
            Value::PhysicsBroad(b) => {
                let b = b.borrow();
                format!("<BroadPhase {} entities, {} pairs>", b.count(), b.pair_count())
            }
            #[cfg(feature = "physik")]
            Value::Phys3d(w) => format!("<PHYS_WORLD {} bodies>", w.borrow().count()),
            #[cfg(feature = "physik")]
            Value::Phys2d(w) => format!("<PHYS2D_WORLD {} bodies>", w.borrow().count()),
            Value::AnimFsm(f) => {
                let f = f.borrow();
                format!("<ANIM_FSM state='{}' ({} states)>", f.current, f.states.len())
            }
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Int(i) | Value::Handle(_, i) => *i != 0,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::Nil => false,
            _ => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "NIL",
            Value::Bool(_) => "BOOLEAN",
            Value::Int(_) => "INTEGER",
            Value::Float(_) => "FLOAT",
            Value::Str(_) => "STRING",
            Value::Tuple(_) => "TUPLE",
            Value::FuncRef(_) => "FUNCREF",
            // Bewusst ebenfalls "FUNCREF": eine gebundene Methode ist fuer den
            // Aufrufer dasselbe Ding wie eine freie Funktion.
            Value::BoundMethod(_) => "FUNCREF",
            Value::Closure(_) => "FUNCREF",
            Value::CompMarker => "COMP_MARKER",
            Value::Array(_) => "ARRAY",
            Value::Map(_) => "MAP",
            Value::Instance(_) => "OBJECT",
            Value::Vec2(_, _) => "VEC2",
            Value::Geld(_) => "GELD",
            Value::Vec3(..) => "VEC3",
            Value::Vec4(..) => "VEC4",
            Value::Quat(..) => "QUAT",
            Value::Mat4(_) => "MAT4",
            Value::Namespace(_) => "NAMESPACE",
            Value::Sprite(_) => "SPRITE",
            Value::File(_) => "FILE",
            Value::Buffer(_) => "BUFFER",
            Value::Tween(_) => "TWEEN",
            Value::Json(_) => "JSON_HANDLE",
            Value::Xml(_) => "XML_HANDLE",
            Value::Save(_) => "SAVE_HANDLE",
            Value::AStar(_) => "ASTAR_GRID",
            Value::Particles(_) => "PARTICLE_SYSTEM",
            Value::Ecs(_) => "ECS_WORLD",
            Value::Coroutine(_) => "COROUTINE",
            Value::Tiled(_) => "TILED_MAP",
            Value::CharController(_) => "CHAR_CONTROLLER",
            Value::PhysicsBroad(_) => "PHYSICS_BROAD",
            #[cfg(feature = "physik")]
            Value::Phys3d(_) => "PHYS_WORLD",
            #[cfg(feature = "physik")]
            Value::Phys2d(_) => "PHYS2D_WORLD",
            Value::AnimFsm(_) => "ANIM_FSM",
            Value::Chart(_) => "CHART",
            Value::Handle(a, _) => crate::handle::name(*a),
        }
    }

    /// Ein Handle als seine Nummer, alles andere unveraendert (fuer die
    /// Stellen, die rechnen oder vergleichen).
    pub fn ohne_handle(&self) -> Value {
        match self { Value::Handle(_, n) => Value::Int(*n), v => v.clone() }
    }

    /// Ein Text-Wert. Nimmt `&str` (dann eine Kopie) oder einen fertigen
    /// `String` (dann ohne Kopie -- `Rc<String>` braucht sonst zwei Allokationen).
    pub fn str_rc(s: impl Into<String>) -> Value {
        Value::Str(Rc::new(s.into()))
    }

    /// Ein Text aus einem Stueck eines anderen (MID$, LEFT$, RIGHT$, CHR$):
    /// ein einzelnes ASCII-Zeichen und der leere Text kommen aus einer
    /// Tafel je Faden, statt jedes Mal zwei Bloecke anzulegen -- eine
    /// Schleife `MID$(t, i, 1)` legte sonst je Zeichen Rc und String an.
    /// Geteilt ist harmlos: an Ort und Stelle angehaengt wird nur, wer den
    /// Text allein haelt (`Rc::get_mut`); die Tafel haelt immer mit.
    pub fn str_stueck(s: &str) -> Value {
        match s.as_bytes() {
            [] => KURZTEXTE.with(|t| Value::Str(t[128].clone())),
            [b] if *b < 128 => KURZTEXTE.with(|t| Value::Str(t[*b as usize].clone())),
            _ => Value::Str(Rc::new(s.to_string())),
        }
    }
}

thread_local! {
    /// Die 128 ASCII-Zeichen als Text, dahinter der leere (`str_stueck`).
    static KURZTEXTE: [Rc<String>; 129] = std::array::from_fn(|i| {
        Rc::new(if i < 128 { (i as u8 as char).to_string() } else { String::new() })
    });
}

pub fn is_num(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Float(_))
}

pub fn as_f64(v: &Value) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Float(f) => *f,
        _ => f64::NAN,
    }
}

/// Die Ordnung zweier Zahlen: zwei INTEGER EXAKT, sonst ueber f64 (None bei
/// NaN). Bis 2026.54 ging jeder Vergleich ueber f64 -- oberhalb von 2^53
/// lieferte `MAX(b, a)` den kleineren Wert, `a = b` war fuer zwei
/// verschiedene Zahlen TRUE (Bericht 3, C1). Jeder Zahlvergleich (`cmp`,
/// `value_eq`, SORT, MIN/MAX/CLAMP, ARRAY_MIN/MAX) geht hier durch.
pub fn zahl_ordnung(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        _ => as_f64(a).partial_cmp(&as_f64(b)),
    }
}

/// Python `==`: cross-numeric (1 == 1.0), sonst typgleich; Tupel elementweise.
pub fn value_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Nil, Value::Nil) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Tuple(x), Value::Tuple(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| value_eq(p, q))
        }
        (Value::Vec2(ax, ay), Value::Vec2(bx, by)) => ax == bx && ay == by,
        (Value::Geld(x), Value::Geld(y)) => x == y,
        (Value::Vec3(ax, ay, az), Value::Vec3(bx, by, bz)) => ax == bx && ay == by && az == bz,
        (Value::Vec4(ax, ay, az, aw), Value::Vec4(bx, by, bz, bw)) =>
            ax == bx && ay == by && az == bz && aw == bw,
        (Value::Quat(ax, ay, az, aw), Value::Quat(bx, by, bz, bw)) =>
            ax == bx && ay == by && az == bz && aw == bw,
        (Value::Mat4(x), Value::Mat4(y)) => x.iter().zip(y.iter()).all(|(p, q)| p == q),
        // Referenz-Typen (ARRAY/MAP/Instanz/Tiled/...) sind ueber Rc aliasbar
        // (`b = a` teilt dasselbe Objekt) -> Gleichheit = Identitaet. Damit ist
        // u.a. `a = a` TRUE (vorher fielen sie auf `=> false`).
        // Review-Fund: nur 4 von ~18 Referenz-Typen hatten einen ptr_eq-Arm --
        // Sprite/Tween/File/Save/AStar/Particles/Ecs/Coroutine/
        // CharController/PhysicsBroad/Phys3d/Phys2d/AnimFsm/Namespace/Json
        // fielen alle auf `_ => false` durch, `IF spr = spr THEN` war also
        // FALSE und ARRAY_INDEXOF(handles, h) konnte ein Handle nie finden.
        (Value::Array(x), Value::Array(y)) => Rc::ptr_eq(x, y),
        (Value::Map(x), Value::Map(y)) => Rc::ptr_eq(x, y),
        (Value::Instance(x), Value::Instance(y)) => Rc::ptr_eq(x, y),
        (Value::Tiled(x), Value::Tiled(y)) => Rc::ptr_eq(x, y),
        (Value::Sprite(x), Value::Sprite(y)) => Rc::ptr_eq(x, y),
        (Value::File(x), Value::File(y)) => Rc::ptr_eq(x, y),
        (Value::Tween(x), Value::Tween(y)) => Rc::ptr_eq(x, y),
        (Value::Json(x), Value::Json(y)) => Rc::ptr_eq(x, y),
        (Value::Xml(x), Value::Xml(y)) => Rc::ptr_eq(x, y),
        (Value::Save(x), Value::Save(y)) => Rc::ptr_eq(x, y),
        (Value::AStar(x), Value::AStar(y)) => Rc::ptr_eq(x, y),
        (Value::Particles(x), Value::Particles(y)) => Rc::ptr_eq(x, y),
        (Value::Ecs(x), Value::Ecs(y)) => Rc::ptr_eq(x, y),
        (Value::Coroutine(x), Value::Coroutine(y)) => Rc::ptr_eq(x, y),
        (Value::CharController(x), Value::CharController(y)) => Rc::ptr_eq(x, y),
        (Value::PhysicsBroad(x), Value::PhysicsBroad(y)) => Rc::ptr_eq(x, y),
        #[cfg(feature = "physik")]
        (Value::Phys3d(x), Value::Phys3d(y)) => Rc::ptr_eq(x, y),
        #[cfg(feature = "physik")]
        (Value::Phys2d(x), Value::Phys2d(y)) => Rc::ptr_eq(x, y),
        (Value::AnimFsm(x), Value::AnimFsm(y)) => Rc::ptr_eq(x, y),
        (Value::Namespace(x), Value::Namespace(y)) => Rc::ptr_eq(x, y),
        // FUNCREF ist ein WERT-Typ (Funktionsname), keine mutierbare Referenz
        // -- `f = @foo` muss unabhaengig davon TRUE sein, ob beide FuncRefs
        // aus demselben LOAD_FUNCREF stammen. `Rc<str> == Rc<str>` vergleicht
        // ueber Deref bereits den STRING-Inhalt (nicht die Pointer-Adresse).
        (Value::FuncRef(x), Value::FuncRef(y)) => x == y,
        // Gebundene Methoden sind gleich, wenn Empfaenger UND Methode gleich
        // sind. Der Empfaenger ist ein Referenz-Typ -- verglichen wird also
        // dieselbe Instanz, nicht eine mit gleichem Inhalt.
        (Value::BoundMethod(x), Value::BoundMethod(y)) =>
            x.1 == y.1 && value_eq(&x.0, &y.0),
        // Eine gebundene Methode ist NIE gleich einer freien Funktion, auch
        // wenn die Namen zufaellig uebereinstimmen.
        (Value::BoundMethod(_), Value::FuncRef(_)) | (Value::FuncRef(_), Value::BoundMethod(_)) => false,
        // Ein Lambda mit Kopien ist nur sich selbst gleich: zwei Anlagen
        // derselben Stelle tragen womoeglich verschiedene Werte.
        (Value::Closure(x), Value::Closure(y)) => Rc::ptr_eq(x, y),
        (Value::CompMarker, Value::CompMarker) => true,
        // Ein Handle ist seiner Art und Nummer gleich; einer nackten Zahl
        // gleich, wenn sie seine Nummer ist (`IF bild = 0`).
        (Value::Handle(x, n), Value::Handle(y, m)) => x == y && n == m,
        (Value::Handle(_, n), v) | (v, Value::Handle(_, n)) => value_eq(&Value::Int(*n), v),
        _ if is_num(a) && is_num(b) => zahl_ordnung(a, b) == Some(std::cmp::Ordering::Equal),
        _ => false,
    }
}

/// Float-Formatierung bit-identisch zu Python `repr(float)`.
///
/// Python (CPython `format_float_short`, Modus 'r') nutzt die kuerzeste
/// Round-Trip-Darstellung und wechselt zu E-Notation, wenn der Dezimalpunkt
/// `decpt <= -4` oder `decpt > 16` liegt (`decpt` = Position des Dezimalpunkts
/// relativ zur ersten signifikanten Ziffer, d.h. `exp + 1`). Sonst Fixpunkt;
/// ganzzahlige Werte bekommen ein `.0`.
///
/// Rusts `{}` liefert die kuerzesten Ziffern (immer Fixpunkt), `{:e}` die
/// kuerzeste Mantisse + Exponent -- daraus rekonstruieren wir Pythons Regel.
pub(crate) fn fmt_float(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_string();
    }
    if f.is_infinite() {
        return if f < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    // Ganzzahlige Floats (inkl. 0.0/-0.0): Python `_fmt` nutzt hier `f"{v:.1f}"`
    // -- IMMER Fixpunkt, auch fuer grosse Betraege (1e16 -> "10000000000000000.0").
    // Nur nicht-ganzzahlige Werte gehen durch `repr` (mit E-Notation-Schwelle).
    if f.fract() == 0.0 {
        return format!("{:.1}", f);
    }
    let neg = f < 0.0;
    let a = f.abs();
    // {:e} -> "m e EXP" mit kuerzester Mantisse m und Dezimalexponent EXP.
    let es = format!("{:e}", a);
    let (mant, exp_s) = es.split_once('e').unwrap();
    let exp: i32 = exp_s.parse().unwrap();
    let decpt = exp + 1;
    let body = if decpt <= -4 || decpt > 16 {
        // E-Notation, Python-Stil: Vorzeichen + min. 2-stelliger Exponent.
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{}{:02}", mant, sign, exp.abs())
    } else {
        // Fixpunkt: kuerzeste Rust-Display-Form, ganzzahlig -> ".0".
        let mut s = format!("{}", a);
        if !s.contains('.') {
            s.push_str(".0");
        }
        s
    };
    if neg {
        format!("-{}", body)
    } else {
        body
    }
}

#[cfg(test)]
mod sortier_tests {
    use super::stabil_sortieren;

    /// Gleiches Ergebnis wie Rusts stabiles Sortieren, fuer viele Laengen.
    #[test]
    fn wie_sort_by_key_und_stabil() {
        let mut z = 1u64;
        for n in 0..200usize {
            let v: Vec<(u64, usize)> = (0..n).map(|k| {
                z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((z >> 33) % 17, k)
            }).collect();
            let mut soll = v.clone();
            soll.sort_by_key(|x| x.0);
            assert_eq!(stabil_sortieren::<_, ()>(v, |a, b| Ok(a.0.cmp(&b.0))), Ok(soll));
        }
    }

    /// Ein Vergleich, der wuerfelt, verliert nichts und bricht nicht ab; ein
    /// Fehler beendet das Sortieren sofort.
    #[test]
    fn wuerfelnder_und_scheiternder_vergleich() {
        let mut z = 1u64;
        let mut ist = stabil_sortieren::<_, ()>((0..500).collect::<Vec<i32>>(), |_, _| {
            z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            Ok(((z >> 40) % 3).cmp(&1))
        }).unwrap();
        ist.sort_unstable();
        assert_eq!(ist, (0..500).collect::<Vec<i32>>());
        let mut rufe = 0;
        assert_eq!(stabil_sortieren(vec![3, 2, 1], |_, _| { rufe += 1; Err("nein") }), Err("nein"));
        assert_eq!(rufe, 1);
    }
}
