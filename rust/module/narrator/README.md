# narrator -- reading aloud almost like a human / Vorlesen fast wie ein Mensch

A module of its own (native library), not part of the runtime: it speaks
long texts in a voice that imitates a short recording, with Qwen3-TTS on
this computer, without Python, best of all on the graphics card. Made for
audio books.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: es spricht lange
Texte mit einer Stimme, die eine kurze Aufnahme nachahmt, mit Qwen3-TTS auf
diesem Rechner, ohne Python, am besten auf der Grafikkarte. Gedacht für
Hörbücher.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-narrator/drachenhauch-modul-narrator.zip --als narrator
```

```basic
IMPORT "narrator"
DIM n AS NARRATOR = NARRATOR_OPEN("stimme")       ' NARRATOR_DOWNLOAD_START fetches the model / holt das Modell
NARRATOR_SET_VOICE(n, "aufnahme.wav", "Hanne drehte den Umschlag um.")
DIM nr AS INTEGER = NARRATOR_SPEAK(n, "Es hatte die ganze Nacht geschneit.")
WHILE NOT NARRATOR_DONE(n, nr)
    SLEEP(20)
WEND
DIM pcm AS BUFFER = NARRATOR_TAKE(n, nr)          ' 16 bit, mono, 24000 Hz
NARRATOR_FREE(n)
```

Manual / Handbuch: [docs/modul-narrator.md](../../../docs/modul-narrator.md),
[docs/en/modul-narrator.md](../../../docs/en/modul-narrator.md).

## Two parts / Zwei Teile

The library is small and only supervises. The work is done by
`narrator_engine` (folder [engine](engine/), qwentts.cpp and ggml with Vulkan
or Metal), a process of its own: a graphics driver that hangs or crashes must
not take the user's program with it. The library starts it again, with fewer
texts at once. Both speak the protocol in `src/protokoll.rs` over pipes.
Die Bibliothek ist klein und beaufsichtigt nur. Gerechnet wird in
`narrator_engine` (Ordner [engine](engine/), qwentts.cpp und ggml mit Vulkan
oder Metal), einem eigenen Prozess: ein Grafiktreiber, der hängt oder
abstürzt, darf das Programm des Nutzers nicht mitnehmen.

| File / Datei | What / Was |
|---|---|
| `src/lib.rs` | the commands / die Befehle |
| `src/maschine.rs` | starts and supervises the engine / startet und beaufsichtigt das Sprechprogramm |
| `src/laden.rs` | fetches the model / holt das Modell |
| `engine/src/qwen.rs` | qwentts.cpp over its C interface / über seine C-Schnittstelle |
| `engine/src/ton.rs` | notices garbled pieces, trims and levels / erkennt Verhaspeltes, schneidet, gleicht an |
| `engine/src/probe.rs` | the test voice / die Prüfstimme |
| `engine/src/vulkan.rs` | loads Vulkan only at run time / lädt Vulkan erst zur Laufzeit |

## Building / Bauen

```bash
cargo build --release                        # the library / die Bibliothek
cd engine && cargo build --release           # the engine / das Sprechprogramm
```

The engine fetches qwentts.cpp at a fixed commit (or takes the folder in
`QWENTTS_SOURCE`) and needs cmake, a C++ compiler and, except on the Mac, the
Vulkan SDK (`glslc`). Without all that, `--no-default-features` builds it with
the test voice only. Put it next to the library in a folder `narrator`.
`beilagen.sh` does this for the release (tag `modul-narrator-<n>`,
`.github/workflows/modul-release.yml`).
Das Sprechprogramm holt qwentts.cpp in einem festen Stand (oder nimmt den
Ordner in `QWENTTS_SOURCE`) und braucht cmake, einen C++-Compiler und, außer
auf dem Mac, das Vulkan SDK (`glslc`).

**Licence / Lizenz:** the module's own code is MIT or Apache 2.0. The engine
contains qwentts.cpp and ggml (MIT) -- see [LICENSE](LICENSE). The model is
not included: Qwen3-TTS 1.7B by Alibaba Cloud, Apache 2.0. Only imitate
voices whose owner has agreed to it. / Ahme nur Stimmen nach, deren Besitzer
das erlaubt hat.
