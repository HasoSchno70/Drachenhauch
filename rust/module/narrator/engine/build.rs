//! Baut qwentts.cpp samt ggml statisch dazu (Feature `qwen`): der Quelltext
//! kommt aus `QWENTTS_SOURCE` oder als festgenagelter Commit von GitHub.
//! Gebraucht werden cmake, git, ein C++-Compiler und, ausser unter macOS
//! (Metal), die Vulkan-Header, SPIRV-Headers und glslc (Vulkan SDK).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "qwen")]
    qwen::bauen();
}

#[cfg(feature = "qwen")]
mod qwen {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const ADRESSE: &str = "https://github.com/ServeurpersoCom/qwentts.cpp";
    const COMMIT: &str = "f7e9ad57e01b2fb6a3f55785d683e09a19cc0153";

    fn git(ordner: &Path, worte: &[&str]) {
        let ok = Command::new("git").current_dir(ordner).args(worte).status().map(|s| s.success()).unwrap_or(false);
        assert!(ok, "git {worte:?} misslang -- oder QWENTTS_SOURCE auf einen Klon von {ADRESSE} setzen");
    }

    fn quelle(aus: &Path) -> PathBuf {
        println!("cargo:rerun-if-env-changed=QWENTTS_SOURCE");
        if let Ok(q) = std::env::var("QWENTTS_SOURCE") { return PathBuf::from(q); }
        let q = aus.join("q");
        if !q.join(".fertig").exists() {
            let _ = std::fs::remove_dir_all(&q);
            std::fs::create_dir_all(&q).unwrap();
            git(&q, &["init", "-q"]);
            git(&q, &["fetch", "-q", "--depth", "1", ADRESSE, COMMIT]);
            git(&q, &["-c", "advice.detachedHead=false", "checkout", "-q", "FETCH_HEAD"]);
            git(&q, &["submodule", "update", "-q", "--init", "--recursive", "--depth", "1"]);
            std::fs::write(q.join(".fertig"), b"").unwrap();
        }
        q
    }

    /// Die fertigen statischen Bibliotheken, wo auch immer cmake sie hinlegt.
    fn bibliotheken(ordner: &Path, funde: &mut Vec<(String, PathBuf)>) {
        for e in std::fs::read_dir(ordner).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { bibliotheken(&p, funde); continue; }
            let name = e.file_name().to_string_lossy().into_owned();
            let kern = name.strip_suffix(".lib").or_else(|| name.strip_prefix("lib").and_then(|n| n.strip_suffix(".a")));
            if let Some(k) = kern { funde.push((k.to_string(), ordner.to_path_buf())); }
        }
    }

    /// Der Ordner mit clangs Laufzeit (libclang_rt.osx.a) unter macOS.
    fn clang_laufzeit() -> PathBuf {
        let aus = Command::new("xcrun").args(["clang", "--print-resource-dir"]).output().expect("xcrun clang laesst sich nicht rufen");
        let ordner = Path::new(String::from_utf8_lossy(&aus.stdout).trim()).join("lib/darwin");
        assert!(ordner.join("libclang_rt.osx.a").exists(), "libclang_rt.osx.a fehlt unter {}", ordner.display());
        ordner
    }

    pub fn bauen() {
        let aus = PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
        let chip = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
        let mut c = cmake::Config::new(quelle(&aus));
        c.profile("Release")
            .define("BUILD_SHARED_LIBS", "OFF")
            .define("CMAKE_POSITION_INDEPENDENT_CODE", "ON")
            // nicht fuer den Rechner, auf dem gebaut wird
            .define("GGML_NATIVE", "OFF")
            .define("GGML_OPENMP", "OFF")
            .define("GGML_BLAS", "OFF")
            .define("GGML_CCACHE", "OFF")
            .build_target("qwen-core");
        if Command::new("ninja").arg("--version").output().is_ok() { c.generator("Ninja"); }
        if chip == "x86_64" {
            for s in ["GGML_AVX", "GGML_AVX2", "GGML_FMA", "GGML_F16C", "GGML_BMI2"] { c.define(s, "ON"); }
        }
        if system == "macos" {
            c.define("GGML_METAL", "ON").define("GGML_METAL_EMBED_LIBRARY", "ON").define("CMAKE_OSX_DEPLOYMENT_TARGET", "13.3");
        } else {
            c.define("GGML_VULKAN", "ON");
        }
        if system == "windows" { c.static_crt(true).define("CMAKE_MSVC_RUNTIME_LIBRARY", "MultiThreaded"); }
        let bau = c.build().join("build");

        let mut funde = Vec::new();
        bibliotheken(&bau, &mut funde);
        // Wer ruft, steht vor dem, der gerufen wird.
        for (name, immer) in [("qwen-core", true), ("ggml", true), ("ggml-vulkan", system != "macos"), ("ggml-metal", system == "macos"),
                              ("ggml-cpu", true), ("ggml-base", true)] {
            if !immer { continue; }
            let (_, ordner) = funde.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name} fehlt unter {}: {funde:?}", bau.display()));
            println!("cargo:rustc-link-search=native={}", ordner.display());
            println!("cargo:rustc-link-lib=static={name}");
        }
        match system.as_str() {
            "windows" => println!("cargo:rustc-link-lib=advapi32"),
            "macos" => {
                println!("cargo:rustc-link-lib=c++");
                for f in ["Foundation", "Metal", "MetalKit", "Accelerate"] { println!("cargo:rustc-link-lib=framework={f}"); }
                // `@available` in ggml-metal ruft __isPlatformVersionAtLeast aus clangs
                // eigener Laufzeit; rustc bindet mit -nodefaultlibs und laesst sie weg.
                println!("cargo:rustc-link-search=native={}", clang_laufzeit().display());
                println!("cargo:rustc-link-lib=static=clang_rt.osx");
            }
            _ => println!("cargo:rustc-link-lib=stdc++"),
        }
    }
}
