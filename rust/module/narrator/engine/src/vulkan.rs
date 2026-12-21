//! Vulkan erst beim Laden des Modells holen. ggml ruft vier Funktionen
//! unmittelbar und den Rest ueber `vkGetInstanceProcAddr`; gegen die
//! Bibliothek gelinkt, startete das Programm auf einem Rechner ohne
//! Vulkan-Treiber gar nicht erst. So fehlt dort nur die Grafikkarte.

use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

type Holen = unsafe extern "system" fn(*mut c_void, *const c_char) -> *const c_void;

#[cfg(windows)]
unsafe fn laden() -> *const c_void {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExA(name: *const c_char, datei: *mut c_void, wie: u32) -> *mut c_void;
        fn GetProcAddress(bibliothek: *mut c_void, name: *const c_char) -> *const c_void;
    }
    // nur aus dem Ordner von Windows, dort legt der Treiber sie ab
    const NUR_SYSTEM32: u32 = 0x800;
    let b = LoadLibraryExA(c"vulkan-1.dll".as_ptr(), std::ptr::null_mut(), NUR_SYSTEM32);
    if b.is_null() { std::ptr::null() } else { GetProcAddress(b, c"vkGetInstanceProcAddr".as_ptr()) }
}

#[cfg(unix)]
unsafe fn laden() -> *const c_void {
    extern "C" {
        fn dlopen(name: *const c_char, wie: i32) -> *mut c_void;
        fn dlsym(bibliothek: *mut c_void, name: *const c_char) -> *const c_void;
    }
    const RTLD_NOW: i32 = 2;
    let b = dlopen(c"libvulkan.so.1".as_ptr(), RTLD_NOW);
    if b.is_null() { std::ptr::null() } else { dlsym(b, c"vkGetInstanceProcAddr".as_ptr()) }
}

fn holen() -> Option<Holen> {
    static H: OnceLock<usize> = OnceLock::new();
    let p = *H.get_or_init(|| unsafe { laden() as usize });
    if p == 0 { None } else { Some(unsafe { std::mem::transmute::<usize, Holen>(p) }) }
}

/// Die Instanz, die ggml angelegt hat -- die Funktionen unten kommen von ihr.
static INSTANZ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[no_mangle]
pub unsafe extern "system" fn vkGetInstanceProcAddr(instanz: *mut c_void, name: *const c_char) -> *const c_void {
    if !instanz.is_null() { INSTANZ.store(instanz as usize, std::sync::atomic::Ordering::Relaxed); }
    match holen() { Some(h) => h(instanz, name), None => std::ptr::null() }
}

unsafe fn funktion(name: &std::ffi::CStr) -> *const c_void {
    let i = INSTANZ.load(std::sync::atomic::Ordering::Relaxed) as *mut c_void;
    let p = vkGetInstanceProcAddr(i, name.as_ptr());
    assert!(!p.is_null(), "Vulkan ohne {name:?}");
    p
}

macro_rules! weiter {
    ($name:ident ( $($a:ident : $t:ty),* ) $(-> $r:ty)?) => {
        #[no_mangle]
        pub unsafe extern "system" fn $name($($a: $t),*) $(-> $r)? {
            static F: OnceLock<usize> = OnceLock::new();
            let p = *F.get_or_init(|| {
                let name = std::ffi::CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()).unwrap();
                funktion(name) as usize
            });
            std::mem::transmute::<usize, unsafe extern "system" fn($($t),*) $(-> $r)?>(p)($($a),*)
        }
    };
}

weiter!(vkGetDeviceProcAddr(geraet: *mut c_void, name: *const c_char) -> *const c_void);
weiter!(vkGetPhysicalDeviceFeatures2(karte: *mut c_void, aus: *mut c_void));
weiter!(vkCmdCopyBuffer(befehle: *mut c_void, von: u64, nach: u64, n: u32, bereiche: *const c_void));
