"""Baut die native Rust-Runtime `drachenhauch_runtime` mit Grafik (raylib).

raylib kompiliert seine C-Quellen via cmake und braucht libclang fuer die
FFI-Bindings (bindgen). Dieses Skript stellt die noetige Umgebung her:
  - Windows: cmake aus den VS Build Tools auf den PATH, LIBCLANG_PATH auf
    die LLVM-Installation (Windows hat keine Paketmanager-Konvention dafuer,
    daher das manuelle Pfad-Raten). cl.exe wird von der `cc`-Crate
    automatisch via vswhere/Registry gefunden.
  - Linux/macOS: cmake/clang kommen ueblicherweise ueber den System-
    Paketmanager (apt/brew/...) und sind dann bereits im PATH bzw. von
    bindgen/clang-sys selbst per llvm-config/pkg-config auffindbar -- hier
    wird nur geprueft, ob sie da sind, nicht nach Pfaden gesucht.

Aufruf:
    python rust\\build_runtime.py            # release, mit Grafik
    python rust\\build_runtime.py --no-graphics
    python rust\\build_runtime.py --debug
    python rust\\build_runtime.py --hardware  # + serial/usb/bt/wifi/midi
    python rust\\build_runtime.py --laufzeiten  # + die drei kleinen Laufzeiten (LAUFZEITEN)
                                              #   fuer `dhrt --export`
    python rust\\build_runtime.py --gegenprobe  # Profil `gegenprobe`: ohne LTO,
                                              #   inkrementell, nach target/gegenprobe/

Ohne Grafik (`--no-graphics`) baut der pure VM-Kern ganz ohne C-Toolchain.

**Cross-Platform-Status:** Entwicklung/CI laufen bisher nur unter Windows.
Der Linux/macOS-Zweig unten ist nach bestem Wissen geschrieben, aber NICHT
auf echter Linux-/macOS-Hardware verifiziert -- bei Problemen bitte ein
Issue mit der genauen Fehlermeldung aufmachen. `wifi`-Feature ist ausserdem
weiterhin nur unter Windows funktionsfaehig (netsh-basiert).
"""
from __future__ import annotations

import os
import platform
import subprocess
import sys
from pathlib import Path
from shutil import copy2, which

HERE = Path(__file__).resolve().parent
CRATE = HERE / "drachenhauch_runtime"

# Schalter fuer raylibs config.h (cmake uebernimmt CFLAGS aus der Umgebung):
# die Tipp-Warteschlange (raylib fasst 16 Zeichen je Bild; eine bestaetigte
# Eingabe aus einer IME, etwa ein japanischer Satz, ist laenger, und der Rest
# fiele still weg -- docs/intern/entwurf-eingabemethoden.md) und JPG, das
# raylib 6.2 per Vorgabe nicht laedt. rust/build_wasm.py setzt dasselbe.
RAYLIB_CFLAGS = "-DMAX_CHAR_PRESSED_QUEUE=256 -DSUPPORT_FILEFORMAT_JPG=1"


def _find_cmake_bin_windows() -> str | None:
    candidates = [
        r"C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin",
        r"C:\Program Files\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin",
        r"C:\Program Files\CMake\bin",
    ]
    for c in candidates:
        if (Path(c) / "cmake.exe").exists():
            return c
    w = which("cmake")
    if w:
        return str(Path(w).parent)
    return None


def _find_libclang_dir_windows() -> str | None:
    for c in [r"C:\Program Files\LLVM\bin", r"C:\Program Files (x86)\LLVM\bin"]:
        if (Path(c) / "libclang.dll").exists():
            return c
    # Wie bei cmake nachfassen, statt nur zwei Verzeichnisse zu raten: wer
    # LLVM woanders liegen hat (scoop/choco, portable, CI-Image), hat clang
    # meist im PATH. Ohne diesen Zweig scheitert der Bau dort mit "LLVM
    # installieren", obwohl es installiert IST.
    w = which("clang") or which("clang-cl")
    if w:
        d = Path(w).parent
        if (d / "libclang.dll").exists():
            return str(d)
    return None


def _setup_windows_toolchain(env: dict[str, str]) -> int:
    cmake = _find_cmake_bin_windows()
    if not cmake:
        print("FEHLER: cmake nicht gefunden (VS Build Tools / CMake installieren)")
        return 1
    env["PATH"] = cmake + os.pathsep + env.get("PATH", "")
    libclang = _find_libclang_dir_windows()
    if not libclang:
        print("FEHLER: libclang.dll nicht gefunden. LLVM installieren "
              "(z.B. `winget install LLVM.LLVM`).")
        return 1
    env["LIBCLANG_PATH"] = libclang
    print(f"cmake:    {cmake}")
    print(f"libclang: {libclang}")
    return 0


def _setup_unix_toolchain(env: dict[str, str]) -> int:
    """Linux/macOS: keine feste Verzeichnisstruktur wie unter Windows --
    cmake/clang werden ueber PATH erwartet (Standard nach Paketmanager-
    Installation). LIBCLANG_PATH wird bewusst NICHT gesetzt, wenn schon
    vorhanden (User-Override) oder clang gefunden wurde -- bindgen/clang-sys
    findet libclang in dem Fall meist selbst (llvm-config/pkg-config)."""
    is_macos = platform.system() == "Darwin"
    if which("cmake") is None:
        hint = "brew install cmake llvm" if is_macos else \
            "sudo apt install cmake clang libclang-dev   # Debian/Ubuntu; Paketname je Distro anders"
        print(f"FEHLER: cmake nicht gefunden. Installieren, z.B.:\n  {hint}")
        return 1
    if which("clang") is None and "LIBCLANG_PATH" not in env:
        hint = ("brew install llvm   # ggf. zusaetzlich LIBCLANG_PATH=\"$(brew --prefix llvm)/lib\" setzen"
                if is_macos else
                "sudo apt install libclang-dev   # Debian/Ubuntu; Paketname je Distro anders")
        print(f"WARNUNG: clang/libclang nicht gefunden -- bindgen (fuer raylib-FFI) "
              f"koennte scheitern. Installieren, z.B.:\n  {hint}")
    return 0


# Die Schalter, die dieses Skript kennt. Ein anderer ist ein Fehler: bis
# 2026.54 ging er still durch, und ein vertippter `--hardwre` (oder das
# `--full` aus zwei Handbuchseiten) baute ohne Hardware (Bericht 3, A6).
SCHALTER = ["--no-graphics", "--debug", "--gegenprobe", "--test", "--no-data",
            "--hardware", "--laufzeiten"]


def main() -> int:
    args = sys.argv[1:]
    fremd = [a for a in args if a not in SCHALTER]
    if fremd:
        print("FEHLER: unbekannte(r) Schalter " + " ".join(fremd) + " -- bekannt sind " + " ".join(SCHALTER))
        return 2
    graphics = "--no-graphics" not in args
    release = "--debug" not in args
    system = platform.system()

    env = dict(os.environ)

    # `--gegenprobe` baut mit dem Profil gleichen Namens (Cargo.toml): wie
    # release, aber ohne LTO -- fuer die vielen Neubauten einer Gegenprobe
    # (ein Neubau nach einer Zeile ~25 s statt ~4 min).
    gegenprobe = "--gegenprobe" in args
    if gegenprobe and ("--test" in args or "--laufzeiten" in args or "--debug" in args):
        print("FEHLER: --gegenprobe baut nur die volle Laufzeit (nicht mit --test, --laufzeiten, --debug)")
        return 2

    if graphics:
        setup_rc = _setup_windows_toolchain(env) if system == "Windows" else _setup_unix_toolchain(env)
        if setup_rc != 0:
            return setup_rc
        # Tipp-Warteschlange und JPG (RAYLIB_CFLAGS oben): sola-raylib bietet
        # dafuer keine Features, und raylibs config.h fragt `#ifndef` -- ein
        # vorab gesetzter Wert gewinnt.
        env["CFLAGS"] = (env.get("CFLAGS", "") + " " + RAYLIB_CFLAGS).strip()

    # `--test` fuehrt die Rust-Unit-Tests aus (mit derselben Toolchain-Env),
    # sonst wird das Binary gebaut.
    if "--test" in args:
        cmd = ["cargo", "test"]
    else:
        cmd = ["cargo", "build"]
        if gegenprobe:
            cmd += ["--profile", "gegenprobe"]
        elif release:
            cmd.append("--release")

    # Feature-Auswahl: graphics (raylib) + Daten-Tier (db/net/http) sind der
    # Standard-Dev-Build. `--no-data` laesst db/net/http weg, `--hardware`
    # nimmt serial/usb/bt/wifi dazu (Phase 4).
    feats = []
    if graphics:
        # `graphics` zieht raylib (Fenster/Input) + Kira (Audio, src/audio.rs).
        # `dialogs` (rfd, native OS-Dateidialoge) ist davon GETRENNT, weil es
        # den WASM-Build blockiert -- auf dem Desktop gehoert es aber dazu.
        feats += ["graphics", "dialogs", "video"]
    # PDF und Physik gehoeren zum vollen Bau; nur die kleinen Laufzeiten
    # (LAUFZEITEN unten) lassen sie weg.
    feats += ["pdf", "physik"]
    if not graphics:
        # Ohne Grafik wie der posix-Job der CI (`ci.yml`): `tray` haengt
        # nicht an raylib und gehoert dazu, sonst liefe `dhrt pruef tray`
        # lokal anders als dort (Bericht 3, A6).
        feats += ["tray"]
    if "--no-data" not in args:
        feats += ["db", "pg", "mysql", "net", "http", "smtp", "jit", "ffi"]
    if "--hardware" in args:
        feats += ["serial", "usb", "bt", "wifi", "midi"]
    if feats:
        cmd += ["--features", " ".join(feats)]

    print("->", " ".join(cmd))
    rc = subprocess.run(cmd, cwd=str(CRATE), env=env).returncode
    if rc == 0 and "--test" not in args:
        profil = "gegenprobe" if gegenprobe else ("release" if release else "debug")
        fensterlaufzeit(Path(env.get("CARGO_TARGET_DIR") or (CRATE / "target")) / profil)
    if rc != 0 or "--laufzeiten" not in args or "--test" in args:
        return rc
    return laufzeiten_bauen(env, release)


def fensterlaufzeit(ordner: Path) -> None:
    """Windows: legt dhrtw.exe neben dhrt.exe -- dieselbe Laufzeit mit dem
    Subsystem "Fenster" (wie pythonw.exe). IDE, Studio und die Werkzeuge im
    Startmenue starten ueber sie, ohne leeres Konsolenfenster daneben
    (src/konsole.rs). Zwei Bytes im Kopf, wie `editbin /SUBSYSTEM:WINDOWS`."""
    quelle = ordner / "dhrt.exe"
    if platform.system() != "Windows" or not quelle.is_file():
        return
    b = bytearray(quelle.read_bytes())
    pe = int.from_bytes(b[0x3C:0x40], "little")
    if b[:2] != b"MZ" or b[pe:pe + 4] != b"PE\0\0":
        print("Hinweis: dhrt.exe hat keinen PE-Kopf -- keine dhrtw.exe")
        return
    stelle = pe + 24 + 68
    b[stelle:stelle + 2] = (2).to_bytes(2, "little")
    ziel = ordner / "dhrtw.exe"
    try:
        ziel.write_bytes(bytes(b))
        print("   " + str(ziel))
    except OSError as e:
        # Laeuft gerade (die IDE aus diesem Bau): die alte bleibt.
        print("Hinweis: dhrtw.exe nicht geschrieben (" + str(e) + ")")


# Die kleinen Laufzeiten fuer `dhrt --export --schlank`: der Export nimmt die
# kleinste, deren Module (`dhrt --version`, Zeile "dabei:") alles abdecken,
# was das Programm benutzt. Der Maschinencode bleibt in beiden -- ohne ihn
# rechneten Programme bis zu hundertmal langsamer.
LAUFZEITEN = [
    # Nur Kern und Maschinencode (2026-11-18): "Hallo Welt" und Werkzeuge
    # ohne Datenbank und Netz -- 16 MB statt 22 (konsole) bzw. 45 (voll).
    ("mini", ["jit", "ffi"]),
    ("konsole", ["db", "pg", "mysql", "net", "http", "smtp", "jit", "ffi"]),
    # "schriften": LOADFONT("sans") -- ohne sie brach ein schlank exportiertes
    # Spiel damit ab, obwohl der Befehl da war (Fassung 2026.31).
    ("spiel", ["graphics", "dialogs", "physik", "schriften", "jit", "ffi"]),
]


def laufzeiten_bauen(env: dict, release: bool) -> int:
    """Baut jede kleine Laufzeit in ein eigenes Zielverzeichnis (sonst
    ueberschriebe sie die volle) und legt sie als
    <ziel>/release/laufzeiten/dhrt-<name>[.exe] neben die volle Laufzeit."""
    ziel = Path(env.get("CARGO_TARGET_DIR") or (CRATE / "target"))
    profil = "release" if release else "debug"
    endung = ".exe" if platform.system() == "Windows" else ""
    ablage = ziel / profil / "laufzeiten"
    ablage.mkdir(parents=True, exist_ok=True)
    for name, feats in LAUFZEITEN:
        eigen = dict(env)
        eigen["CARGO_TARGET_DIR"] = str(ziel / ("laufzeit-" + name))
        cmd = ["cargo", "build", "--locked", "--features", " ".join(feats)]
        if release:
            cmd.append("--release")
        print("-> [" + name + "]", " ".join(cmd))
        rc = subprocess.run(cmd, cwd=str(CRATE), env=eigen).returncode
        if rc != 0:
            print("FEHLER: die Laufzeit '" + name + "' liess sich nicht bauen")
            return rc
        quelle = Path(eigen["CARGO_TARGET_DIR"]) / profil / ("dhrt" + endung)
        copy2(quelle, ablage / ("dhrt-" + name + endung))
        print("   " + str(ablage / ("dhrt-" + name + endung)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
