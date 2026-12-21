# MP3 und Opus schreiben: das Modul audioenc

Drachenhauch spricht mit `SPEAK_SOUND` und speichert Ton mit
`AUDIO_SAVE_WAV` -- als WAV, und das ist groß: eine Stunde Sprache sind
115 MB. `audioenc` schreibt denselben Ton als MP3 (etwa 28 MB je Stunde) oder
als Opus (etwa 14 MB), Stück für Stück, wie er entsteht, mit Titel, Sprecher,
Album und Nummer. Gedacht ist es für Hörbücher und alles, was man aufs
Telefon legt. Es ist ein [eigenes Modul](eigene-module.md) -- eine
Bibliothek, die `IMPORT "audioenc"` lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche audioenc
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-audioenc/drachenhauch-modul-audioenc.zip --als audioenc
```

Das legt die Bibliothek für alle Systeme nach `pakete/audioenc/`. Selbst
bauen: `cargo build --release` in
[`rust/module/audioenc`](../rust/module/audioenc/README.md) (dafür braucht
es einen C-Compiler und cmake) und die Bibliothek neben das Programm legen.

## Eine Datei umwandeln

```basic
IMPORT "audio"
IMPORT "audioenc"
DIM s AS SOUND = SPEAK_SOUND("Es war einmal ein Drache, der konnte nicht fliegen.")
AUDIO_SAVE_WAV(s, "satz.wav")
AUDIOENC_CONVERT("satz.wav", "satz.mp3")
AUDIOENC_CONVERT("satz.wav", "satz.opus")
```

Was entsteht, sagt die Endung: `.mp3` oder `.opus` (`.ogg` geht auch, das
ist dasselbe). `AUDIOENC_CONVERT` liest WAV mit 8, 16, 24 oder 32 Bit und
32-Bit-Gleitkomma, mono oder Stereo.

## Stück für Stück

Ein Hörbuch entsteht Satz für Satz. Statt alles erst als WAV zu sammeln,
nimmt eine offene Datei jedes Stück, sobald es da ist:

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

`AUDIOENC_WRITE` nimmt einen BUFFER mit 16-Bit-Werten (little endian), bei
zwei Kanälen abwechselnd links und rechts -- so, wie sie hinter dem Kopf
einer WAV-Datei stehen. Die Rate gibt `AUDIOENC_OPEN` an: dieselbe, mit der
der Ton aufgenommen ist, bei den Stimmen von Windows meist 16000.
`AUDIOENC_CLOSE` schreibt den Rest und schließt die Datei; erst danach ist
sie vollständig. `AUDIOENC_FREE` schließt sie ebenso, falls das noch nicht
geschehen ist.

## Angaben

`AUDIOENC_SET_TAG(e, key, value)` vor dem ersten `AUDIOENC_WRITE`:

| Angabe | MP3 (ID3v2.3) | Opus |
|---|---|---|
| `title` | TIT2 | TITLE |
| `artist` | TPE1 | ARTIST |
| `album` | TALB | ALBUM |
| `albumartist` | TPE2 | ALBUMARTIST |
| `track` | TRCK | TRACKNUMBER |
| `year` | TYER | DATE |
| `genre` | TCON | GENRE |
| `comment` | COMM | COMMENT |

Groß und klein ist gleich, ein leerer Wert nimmt die Angabe wieder weg. Die
Texte stehen bei MP3 in UTF-16, damit Umlaute auch in älteren Abspielern
ankommen, bei Opus in UTF-8.

## Wie gut

`kbps` in `AUDIOENC_OPEN` und `AUDIOENC_CONVERT` ist die Datenrate. Ohne
Angabe (0) nimmt das Modul, was für Sprache reicht:

| Format | Vorgabe | erlaubt |
|---|---|---|
| MP3 | 64 je Kanal | 8, 16, 24, 32, 40, 48, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320 |
| Opus | 32 je Kanal | 6 bis 510 |

Für Musik eher 128 bis 192 (MP3) oder 96 bis 128 (Opus). Opus klingt bei
derselben Größe besser, MP3 spielt dafür jedes Gerät ab, auch alte
Autoradios. Opus nimmt Ton mit 8, 12, 16, 24 oder 48 kHz unmittelbar; jede
andere Rate (etwa 22050 oder 44100) rechnet das Modul auf 48 kHz um. MP3
nimmt 8000 bis 48000 Hz.

## Befehle

| Befehl | Was er tut |
|---|---|
| `AUDIOENC_OPEN(path, rate, channels = 1, kbps = 0)` | legt eine `.mp3`-, `.opus`- oder `.ogg`-Datei an; liefert ein `AUDIOENC` |
| `AUDIOENC_SET_TAG(enc, key, value)` | eine Angabe, vor dem ersten Schreiben |
| `AUDIOENC_WRITE(enc, pcm)` | hängt Ton an: 16 Bit, bei Stereo abwechselnd |
| `AUDIOENC_SECONDS(enc)` | so viele Sekunden stehen schon drin |
| `AUDIOENC_CLOSE(enc)` | schreibt den Rest und schließt die Datei; noch einmal: nichts |
| `AUDIOENC_FREE(enc)` | gibt das Handle frei, eine offene Datei wird vorher geschlossen |
| `AUDIOENC_CONVERT(source, target, kbps = 0)` | wandelt eine WAV-Datei in MP3 oder Opus |

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`AUDIOENC_OPEN: 'x.wav': die Endung muss .mp3, .opus oder .ogg sein`,
`AUDIOENC_OPEN: kbps 50 gibt es bei MP3 nicht -- 8, 16, …`,
`AUDIOENC_SET_TAG: Angaben gehen nur vor dem ersten AUDIOENC_WRITE`,
`AUDIOENC_WRITE: die Datei ist schon geschlossen`,
`AUDIOENC_CONVERT: 'text.wav': keine WAV-Datei`. Nach `AUDIOENC_FREE`
meldet sich das Handle wie jedes andere.

## Lizenz

Der eigene Code des Moduls steht unter MIT oder Apache-2.0 wie Drachenhauch.
Die Bibliothek enthält aber **LAME** für MP3, unter der **LGPL** (2 oder
später, statisch gelinkt), dazu libopus und ogg unter BSD-Lizenzen. Wer ein
Programm mit dem Modul weitergibt, legt die Datei `LICENSE` aus dem Paket
neben die Bibliothek; sie enthält alle drei Lizenztexte und sagt, wo die
Quellen liegen. Der eigene Programmtext fällt nicht darunter: er lädt die
Bibliothek nur.
