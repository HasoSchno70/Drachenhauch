# Reading aloud almost like a human: the narrator module

`SPEAK` reads with the voices of the system, and you can hear it. `narrator`
speaks with Qwen3-TTS, a speech model that imitates a short recording: the
voice stresses words, pauses, and sounds the same throughout a whole book.
It works on this computer, without a network and without Python, best of all
on the graphics card. It is meant for audio books, narration in games and
announcements recorded in advance. It is a
[module of its own](eigene-module.md) -- a library that `IMPORT "narrator"`
loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche narrator
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-narrator/drachenhauch-modul-narrator.zip --als narrator
```

This puts the library for all systems into `pakete/narrator/` and, next to
it in a folder `narrator`, the speaking program `narrator_engine`. The two
belong together; `--export` takes both along.

The model is not included. It is 2.4 GB, and a program had better ask before
fetching it:

```basic
IMPORT "narrator"
CONST MODELL = "stimme"
IF NOT NARRATOR_MODEL_EXISTS(MODELL) THEN
    NARRATOR_DOWNLOAD_START(MODELL)
    WHILE NARRATOR_DOWNLOAD_STATE$() = "running"
        PRINT INT(NARRATOR_DOWNLOAD_PROGRESS() * 100); " %"
        SLEEP(1000)
    WEND
    IF NARRATOR_DOWNLOAD_STATE$() = "failed" THEN PRINT NARRATOR_DOWNLOAD_ERROR$()
END IF
```

It downloads in the background, checks every file against its checksum and,
after an interruption, continues where it stopped.

## Speaking a text

It needs a recording of the voice, 5 to 15 seconds long and calmly spoken,
and the words that go with it. After that `NARRATOR_SPEAK` queues texts and
does not wait:

```basic
IMPORT "narrator"
IMPORT "audioenc"
DIM n AS NARRATOR = NARRATOR_OPEN("stimme")
NARRATOR_SET_VOICE(n, "aufnahme.wav", "Hanne drehte den Umschlag um.")

DIM saetze AS ARRAY OF STRING = ["Es hatte die ganze Nacht geschneit.", "Niemand war auf der Straße."]
DIM nummern AS ARRAY OF INTEGER
DIM satz AS STRING
FOR EACH satz IN saetze
    ARRAY_PUSH(nummern, NARRATOR_SPEAK(n, satz))
NEXT

DIM e AS AUDIOENC = AUDIOENC_OPEN("kapitel.mp3", NARRATOR_SAMPLE_RATE())
DIM nr AS INTEGER
FOR EACH nr IN nummern
    WHILE NOT NARRATOR_DONE(n, nr)
        SLEEP(20)
    WEND
    AUDIOENC_WRITE(e, NARRATOR_TAKE(n, nr))
NEXT
AUDIOENC_CLOSE(e)
NARRATOR_FREE(n)
```

`NARRATOR_TAKE` returns a BUFFER of 16-bit values, mono, 24000 Hz -- just
what [audioenc](modul-audioenc.md) takes. Silence at the start and end is cut
off, and every piece is equally loud; the pause between two sentences is up
to the program.

One to three sentences per job sound best, up to about 250 characters. The
card works on several jobs at once -- so queue them all right away rather
than one after the other.

`language` in `NARRATOR_SET_VOICE` is the language of the texts: `german`,
`english`, `french`, `spanish`, `italian`, `portuguese`, `russian`,
`chinese`, `japanese`, `korean` or `auto`.

**Only imitate voices whose owner has agreed to it.**

## How fast

Measured with 48 pieces of prose, just under five minutes of sound in all:

| Computer | `batch` | sound per second of work | memory of the card |
|---|---|---|---|
| GeForce RTX 5070 | 8 | 20 s | 8 GB |
| GeForce RTX 5070 | 4 | 14 s | 6.5 GB |
| GeForce RTX 5070 | 1 | 7 s | 5 GB |

The module takes as many texts at once as fit into the memory that is free
at the moment, `batch` at most. It runs on Windows and Linux on any card with
Vulkan, on the Mac with Metal (macOS 13.3 or later); tried out so far with an NVIDIA card on
Windows. Without a graphics card the processor does the
work, much slower than you listen. A game in the background slows it down: if
there is not enough memory, it says so.

## When something goes wrong

The work is done in a program of its own, not in yours. If the driver crashes
or hangs, the module restarts it, with fewer texts at once, and catches up on
what was open (`NARRATOR_RESTART_COUNT`). A text it keeps failing on fails
alone; `NARRATOR_TAKE` reports it as an error. If nothing works any more,
`NARRATOR_STATE$` is `"failed"`, and `NARRATOR_ERROR$` says why.

If the voice gets stuck -- it does not stop or swallows the sentence -- the
module notices from the length and speaks it again.

## Events

A program waiting for input (`WINDOW_WAIT_EVENTS`) is woken up:
`MODULE_EVENT_NEXT("narrator")` fetches the next event,
`MODULE_EVENT_KIND$()` its kind and `MODULE_EVENT_DATA$()` the data.

| Kind | Data |
|---|---|
| `ready` | the model is loaded: the graphics card |
| `done` | a job has finished, successfully or not: its number |
| `failed` | it no longer works: why |
| `download` | the download is over: `done` or `failed` |

## Trying it without a model

`NARRATOR_OPEN("test")` needs neither a model nor a graphics card: instead of
speaking it hums, 60 milliseconds per character. For tests this voice plays
what can go wrong: `[crash]` in the text makes the speaking program crash,
`[hang]` makes it stand still, `[fail]` fails, `[slow]` takes five seconds.

## A source of your own

`NARRATOR_DOWNLOAD_START(folder, source)` downloads from a server of your own.
Next to the files there is a `narrator.txt` with one line per file: name,
bytes, SHA-256.

## Commands

| Command | What it does |
|---|---|
| `NARRATOR_OPEN(model, batch = 8)` | loads the model from this folder in the background, at most `batch` (1 to 8) texts at once; returns a `NARRATOR` |
| `NARRATOR_SET_VOICE(narrator, wav, transcript, language = "german")` | whom it imitates; applies to everything after it |
| `NARRATOR_SPEAK(narrator, text)` | queues a text; returns the number of the job |
| `NARRATOR_DONE(narrator, job)` | whether the job has finished, successfully or not |
| `NARRATOR_TAKE(narrator, job)` | takes the sound of a finished job, once; a failed one is an error |
| `NARRATOR_PENDING_COUNT(narrator)` | how many jobs are still open |
| `NARRATOR_CANCEL(narrator)` | forgets all jobs |
| `NARRATOR_STATE$(narrator)` | `"loading"`, `"ready"` or `"failed"` |
| `NARRATOR_ERROR$(narrator)` | why it does not work |
| `NARRATOR_DEVICE$(narrator)` | the graphics card or `"CPU"` |
| `NARRATOR_RESTART_COUNT(narrator)` | how often it had to be restarted |
| `NARRATOR_FREE(narrator)` | ends the speaking program and releases the card |
| `NARRATOR_SAMPLE_RATE()` | the sample rate of the sound, 24000 |
| `NARRATOR_MODEL_EXISTS(folder)` | whether there is a complete model in the folder |
| `NARRATOR_MODEL_SIZE()` | how many bytes the download fetches |
| `NARRATOR_DOWNLOAD_START(folder, source = "")` | fetches the model in the background |
| `NARRATOR_DOWNLOAD_STATE$()` | `"running"`, `"done"`, `"failed"` or empty |
| `NARRATOR_DOWNLOAD_PROGRESS()` | how far the download is, 0 to 1 |
| `NARRATOR_DOWNLOAD_ERROR$()` | why the download failed |
| `NARRATOR_DOWNLOAD_CANCEL()` | stops the download; what has arrived stays |

## Environment variables

| Name | What for |
|---|---|
| `NARRATOR_DEVICE=cpu` | uses the processor instead of the graphics card |
| `NARRATOR_LOG=1` | writes to stderr what the speaking program reports |
| `NARRATOR_ENGINE` | a different speaking program (full path) |
| `NARRATOR_TIMEOUT_MS` | how long it may stay silent before it counts as hanging |

## Licence

The module's own code is under MIT or Apache-2.0, like Drachenhauch. The
speaking program contains qwentts.cpp and ggml, both MIT; their texts are in
`LICENSE.txt` next to it. The model is Qwen3-TTS 1.7B by Alibaba Cloud under
Apache-2.0.
