# Writing MP3 and Opus: the audioenc module

Drachenhauch speaks with `SPEAK_SOUND` and saves sound with
`AUDIO_SAVE_WAV` -- as WAV, and that is big: an hour of speech is 115 MB.
`audioenc` writes the same sound as MP3 (about 28 MB per hour) or as Opus
(about 14 MB), piece by piece as it comes, with title, narrator, album and
track number. It is meant for audio books and anything that goes onto a
phone. It is a [module of its own](eigene-module.md) -- a library that
`IMPORT "audioenc"` loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche audioenc
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-audioenc/drachenhauch-modul-audioenc.zip --als audioenc
```

This puts the library for all systems into `pakete/audioenc/`. To build it
yourself: `cargo build --release` in
[`rust/module/audioenc`](../../rust/module/audioenc/README.md) (this needs a
C compiler and cmake) and put the library next to the program.

## Converting a file

```basic
IMPORT "audio"
IMPORT "audioenc"
DIM s AS SOUND = SPEAK_SOUND("Es war einmal ein Drache, der konnte nicht fliegen.")
AUDIO_SAVE_WAV(s, "satz.wav")
AUDIOENC_CONVERT("satz.wav", "satz.mp3")
AUDIOENC_CONVERT("satz.wav", "satz.opus")
```

The extension says what is made: `.mp3` or `.opus` (`.ogg` works too, it is
the same). `AUDIOENC_CONVERT` reads WAV with 8, 16, 24 or 32 bits and 32-bit
float, mono or stereo.

## Piece by piece

An audio book comes sentence by sentence. Instead of collecting everything
as WAV first, an open file takes each piece as soon as it is there:

```basic
IMPORT "audioenc"
DIM e AS AUDIOENC = AUDIOENC_OPEN("03 Das Hafenamt.mp3", 16000)
AUDIOENC_SET_TAG(e, "title", "Das Hafenamt")
AUDIOENC_SET_TAG(e, "artist", "Marit Kessler")
AUDIOENC_SET_TAG(e, "album", "Nebel über Kalmar")
AUDIOENC_SET_TAG(e, "track", "3")
DIM satz AS BUFFER
FOR EACH satz IN saetze
    AUDIOENC_WRITE(e, satz)
NEXT
PRINT AUDIOENC_SECONDS(e); " Sekunden"
AUDIOENC_CLOSE(e)
```

`AUDIOENC_WRITE` takes a BUFFER of 16-bit samples (little endian), for two
channels alternating left and right -- the way they stand behind the header
of a WAV file. `AUDIOENC_OPEN` gives the rate: the one the sound was made
with, usually 16000 for the Windows voices. `AUDIOENC_CLOSE` writes the rest
and closes the file; only then is it complete. `AUDIOENC_FREE` closes it as
well if that has not happened yet.

## Tags

`AUDIOENC_SET_TAG(e, key, value)` before the first `AUDIOENC_WRITE`:

| Tag | MP3 (ID3v2.3) | Opus |
|---|---|---|
| `title` | TIT2 | TITLE |
| `artist` | TPE1 | ARTIST |
| `album` | TALB | ALBUM |
| `albumartist` | TPE2 | ALBUMARTIST |
| `track` | TRCK | TRACKNUMBER |
| `year` | TYER | DATE |
| `genre` | TCON | GENRE |
| `comment` | COMM | COMMENT |

Case does not matter, an empty value removes the tag again. In MP3 the texts
are UTF-16, so umlauts arrive in older players too; in Opus they are UTF-8.

## How good

`kbps` in `AUDIOENC_OPEN` and `AUDIOENC_CONVERT` is the bit rate. Without it
(0) the module takes what is enough for speech:

| Format | Default | Allowed |
|---|---|---|
| MP3 | 64 per channel | 8, 16, 24, 32, 40, 48, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320 |
| Opus | 32 per channel | 6 to 510 |

For music rather 128 to 192 (MP3) or 96 to 128 (Opus). Opus sounds better
at the same size, MP3 plays on every device, old car radios included. Opus
takes sound at 8, 12, 16, 24 or 48 kHz directly; any other rate (such as
22050 or 44100) the module converts to 48 kHz. MP3 takes 8000 to 48000 Hz.

## Commands

| Command | What it does |
|---|---|
| `AUDIOENC_OPEN(path, rate, channels = 1, kbps = 0)` | creates a `.mp3`, `.opus` or `.ogg` file; returns an `AUDIOENC` |
| `AUDIOENC_SET_TAG(enc, key, value)` | a tag, before the first write |
| `AUDIOENC_WRITE(enc, pcm)` | appends sound: 16 bits, alternating for stereo |
| `AUDIOENC_SECONDS(enc)` | how many seconds are in it so far |
| `AUDIOENC_CLOSE(enc)` | writes the rest and closes the file; again: nothing |
| `AUDIOENC_FREE(enc)` | frees the handle, an open file is closed first |
| `AUDIOENC_CONVERT(source, target, kbps = 0)` | converts a WAV file to MP3 or Opus |

## Errors

In the usual wording, German, English under `DHRT_LANG=en`:
`AUDIOENC_OPEN: 'x.wav': die Endung muss .mp3, .opus oder .ogg sein`,
`AUDIOENC_OPEN: kbps 50 gibt es bei MP3 nicht -- 8, 16, …`,
`AUDIOENC_SET_TAG: Angaben gehen nur vor dem ersten AUDIOENC_WRITE`,
`AUDIOENC_WRITE: die Datei ist schon geschlossen`,
`AUDIOENC_CONVERT: 'text.wav': keine WAV-Datei`. After `AUDIOENC_FREE` the
handle reports like any other.

## License

The module's own code is MIT or Apache-2.0 like Drachenhauch. The library,
however, contains **LAME** for MP3, under the **LGPL** (2 or later, linked
statically), and libopus and ogg under BSD licenses. Whoever passes on a
program with the module puts the file `LICENSE` from the package next to the
library; it holds all three license texts and says where the sources are.
Your own program text is not affected: it only loads the library.
