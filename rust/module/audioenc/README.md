# audioenc -- MP3 and Opus files for Drachenhauch / MP3- und Opus-Dateien für Drachenhauch

A module of its own (native library), not part of the runtime: it writes
sound as MP3 or Opus, piece by piece as it comes, with title, artist, album
and track number, or converts a WAV file. Made for audio books from
`SPEAK_SOUND`: an hour of speech is about 28 MB as MP3 and 14 MB as Opus
instead of 115 MB as WAV.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: es schreibt Ton als
MP3 oder Opus, Stück für Stück, wie er entsteht, mit Titel, Sprecher, Album
und Nummer, oder wandelt eine WAV-Datei um. Gedacht für Hörbücher aus
`SPEAK_SOUND`: eine Stunde Sprache sind als MP3 etwa 28 MB, als Opus 14 MB
statt 115 MB als WAV.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-audioenc/drachenhauch-modul-audioenc.zip --als audioenc
```

```basic
IMPORT "audioenc"
IMPORT "audio"
DIM s AS SOUND = SPEAK_SOUND("Es war einmal.")
AUDIO_SAVE_WAV(s, "satz.wav")
AUDIOENC_CONVERT("satz.wav", "satz.mp3")

DIM e AS AUDIOENC = AUDIOENC_OPEN("kapitel.opus", 16000)
AUDIOENC_SET_TAG(e, "title", "Das Hafenamt")
AUDIOENC_SET_TAG(e, "track", "3")
AUDIOENC_WRITE(e, pcm)       ' BUFFER, 16 bit, little endian / 16 Bit
AUDIOENC_CLOSE(e)
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `AUDIOENC_OPEN(path, rate, channels = 1, kbps = 0) AS AUDIOENC` | a new `.mp3`, `.opus` or `.ogg` file / eine neue Datei |
| `AUDIOENC_SET_TAG(enc, key, value)` | title, artist, album, albumartist, track, year, genre, comment -- before the first write / vor dem ersten Schreiben |
| `AUDIOENC_WRITE(enc, pcm)` | append 16-bit samples, interleaved for stereo / Ton anhängen |
| `AUDIOENC_SECONDS(enc) AS FLOAT` | seconds written so far / so viele Sekunden stehen schon drin |
| `AUDIOENC_CLOSE(enc)`, `AUDIOENC_FREE(enc)` | finish the file / die Datei abschließen |
| `AUDIOENC_CONVERT(source, target, kbps = 0)` | WAV to MP3 or Opus / WAV umwandeln |

Manual / Handbuch: [docs/modul-audioenc.md](../../../docs/modul-audioenc.md),
[docs/en/modul-audioenc.md](../../../docs/en/modul-audioenc.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-audioenc-<n>`)
for Windows, Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the
commands and MP3), `src/opus.rs` (Opus in Ogg), `src/umrechnen.rs` (sample
rates for Opus), `src/tags.rs` (ID3v2.3 and Opus comments), `src/wav.rs`
(reading WAV). `cargo test` encodes and decodes again. Building needs a C
compiler and, for libopus, cmake.

**Licence / Lizenz:** the module's own code is MIT or Apache 2.0. The
library contains LAME (LGPL 2 or later), libopus and ogg (BSD) -- see
[LICENSE](LICENSE), which goes into the package and should stay next to the
library. / Der eigene Code steht unter MIT oder Apache 2.0, die Bibliothek
enthält LAME (LGPL), libopus und ogg (BSD); `LICENSE` gehört neben sie.
