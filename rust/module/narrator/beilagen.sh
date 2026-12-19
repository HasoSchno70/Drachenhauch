#!/usr/bin/env bash
# Baut das Sprechprogramm (engine/) und legt es als Beilage ab -- gerufen von
# .github/workflows/modul.yml nach dem Bau der Bibliothek:
#
#   beilagen.sh <ordner des systems>      (aus/windows-x86_64 ...)
#
# Unter Linux braucht ggml die Vulkan-Header und glslc aus den Paketen, unter
# Windows das Vulkan SDK (festgenagelt, mit Pruefsumme); macOS rechnet mit
# Metal und braucht nichts. Auf einem eigenen Rechner, auf dem das schon da
# ist (VULKAN_SDK gesetzt), holt es nichts.
set -euo pipefail

ziel="$(mkdir -p "$1/narrator" && cd "$1/narrator" && pwd)"
cd "$(dirname "$0")/engine"

SDK=1.4.370.0
SDK_SHA=05b984f7279c82b5e4cee9db326ade1f759230fa07a37f5f1f486f158f3a4102

case "$(uname -s)" in
    Linux)
        if ! command -v glslc >/dev/null || [ ! -f /usr/include/vulkan/vulkan.hpp ]; then
            sudo apt-get update -q
            sudo apt-get install -y -q libvulkan-dev glslc spirv-headers cmake
        fi
        ;;
    Darwin)
        # dieselbe Untergrenze wie fuer ggml (engine/build.rs)
        export MACOSX_DEPLOYMENT_TARGET=13.3
        ;;
    MINGW* | MSYS*)
        if [ -z "${VULKAN_SDK:-}" ]; then
            hier="$(mktemp -d)"
            curl -fsSL --retry 5 -o "$hier/sdk.exe" "https://sdk.lunarg.com/sdk/download/$SDK/windows/vulkansdk-windows-X64-$SDK.exe"
            echo "$SDK_SHA  $hier/sdk.exe" | sha256sum -c -
            export VULKAN_SDK='C:\VulkanSDK\'"$SDK"
            "$hier/sdk.exe" --root "$VULKAN_SDK" --accept-licenses --default-answer --confirm-command install copy_only=1
        fi
        PATH="$(cygpath -u "$VULKAN_SDK")/Bin:$PATH"
        # kurz: die Wege im Bau von ggml stossen sonst an die 260 Zeichen
        export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-C:/narr}"
        ;;
esac

cargo test --release --locked
cargo build --release --locked

bau="${CARGO_TARGET_DIR:-target}/release"
if [ -f "$bau/narrator_engine.exe" ]; then cp "$bau/narrator_engine.exe" "$ziel/"; else cp "$bau/narrator_engine" "$ziel/"; fi
cp ../LICENSE "$ziel/LICENSE.txt"
ls -l "$ziel"
