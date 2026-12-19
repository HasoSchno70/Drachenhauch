# Vorlesen fast wie ein Mensch: das Modul narrator

`SPEAK` liest mit den Stimmen des Systems vor, und das hört man. `narrator`
spricht mit Qwen3-TTS, einem Sprachmodell, das eine kurze Aufnahme nachahmt:
die Stimme betont, macht Pausen und klingt über ein ganzes Buch gleich.
Gerechnet wird auf diesem Rechner, ohne Netz und ohne Python, am besten auf
der Grafikkarte. Gedacht ist es für Hörbücher, Vorgelesenes in Spielen und
Ansagen, die man vorher aufnimmt. Es ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die
`IMPORT "narrator"` lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche narrator
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-narrator/drachenhauch-modul-narrator.zip --als narrator
```

Das legt die Bibliothek für alle Systeme nach `pakete/narrator/` und
daneben in einen Ordner `narrator` das Sprechprogramm `narrator_engine`. Die
beiden gehören zusammen; `--export` nimmt sie mit.

Das Modell ist nicht dabei. Es sind 2,4 GB, und ein Programm fragt besser,
bevor es sie holt:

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

Es lädt im Hintergrund, prüft jede Datei an ihrer Prüfsumme und macht nach
einem Abbruch dort weiter, wo es aufhörte.

## Einen Text sprechen

Es braucht eine Aufnahme der Stimme, 5 bis 15 Sekunden lang und ruhig
gesprochen, und den Wortlaut dazu. Danach stellt `NARRATOR_SPEAK` Texte an
und wartet nicht:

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

`NARRATOR_TAKE` liefert einen BUFFER mit 16-Bit-Werten, mono, 24000 Hz --
so, wie [audioenc](modul-audioenc.md) ihn nimmt. Pausen am Anfang und Ende
sind abgeschnitten, und jedes Stück ist gleich laut; die Pause zwischen zwei
Sätzen legt das Programm selbst dazwischen.

Am besten klingen ein bis drei Sätze je Auftrag, bis etwa 250 Zeichen. Die
Karte rechnet mehrere Aufträge zugleich -- also gleich alle anstellen, nicht
einen nach dem anderen.

`language` in `NARRATOR_SET_VOICE` ist die Sprache der Texte: `german`,
`english`, `french`, `spanish`, `italian`, `portuguese`, `russian`,
`chinese`, `japanese`, `korean` oder `auto`.

**Ahme nur Stimmen nach, deren Besitzer das erlaubt hat.**

## Wie schnell

Gemessen an 48 Stücken Prosa, zusammen knapp fünf Minuten Ton:

| Rechner | `batch` | Ton je Sekunde Rechenzeit | Speicher der Karte |
|---|---|---|---|
| GeForce RTX 5070 | 8 | 20 s | 8 GB |
| GeForce RTX 5070 | 4 | 14 s | 6,5 GB |
| GeForce RTX 5070 | 1 | 7 s | 5 GB |

Das Modul nimmt so viele Texte zugleich, wie in den Speicher passen, der
gerade frei ist, höchstens `batch`. Es läuft unter Windows und Linux auf
jeder Karte mit Vulkan, auf dem Mac mit Metal (ab macOS 13.3); ausprobiert ist es mit einer
Karte von NVIDIA unter Windows. Ohne Grafikkarte rechnet der
Prozessor, viel langsamer, als man zuhört. Ein Spiel im Hintergrund bremst:
reicht der Speicher nicht, sagt es das.

## Wenn etwas schiefgeht

Gerechnet wird in einem eigenen Programm, nicht in deinem. Stürzt der
Treiber ab oder bleibt stehen, startet das Modul es neu, mit weniger Texten
zugleich, und holt nach, was offen war (`NARRATOR_RESTART_COUNT`). Ein Text,
an dem es immer wieder scheitert, misslingt allein; `NARRATOR_TAKE` meldet
ihn als Fehler. Geht gar nichts mehr, steht `NARRATOR_STATE$` auf
`"failed"`, und `NARRATOR_ERROR$` sagt, warum.

Verhaspelt sich die Stimme -- sie hört nicht auf oder verschluckt den Satz
--, merkt das Modul es an der Länge und spricht ihn noch einmal.

## Ereignisse

Wer auf Eingaben wartet (`WINDOW_WAIT_EVENTS`), wird geweckt:
`MODULE_EVENT_NEXT("narrator")` liefert das nächste Ereignis,
`MODULE_EVENT_KIND$()` seine Art und `MODULE_EVENT_DATA$()` die Daten.

| Art | Daten |
|---|---|
| `ready` | das Modell ist geladen: die Grafikkarte |
| `done` | ein Auftrag ist fertig, gelungen oder nicht: seine Nummer |
| `failed` | es geht nicht mehr: warum |
| `download` | das Laden ist zu Ende: `done` oder `failed` |

## Ohne Modell ausprobieren

`NARRATOR_OPEN("test")` braucht weder Modell noch Grafikkarte: statt zu
sprechen, brummt es, 60 Millisekunden je Zeichen. Für Prüfungen spielt die
Prüfstimme nach, was schiefgehen kann: `[crash]` im Text lässt das
Sprechprogramm abstürzen, `[hang]` lässt es stehen, `[fail]` misslingt,
`[slow]` dauert fünf Sekunden.

## Eine eigene Quelle

`NARRATOR_DOWNLOAD_START(folder, source)` lädt von einem eigenen Server. Dort
liegt neben den Dateien eine `narrator.txt` mit einer Zeile je Datei: Name,
Bytes, SHA-256.

## Befehle

| Befehl | Was er tut |
|---|---|
| `NARRATOR_OPEN(model, batch = 8)` | lädt das Modell aus diesem Ordner im Hintergrund, höchstens `batch` (1 bis 8) Texte zugleich; liefert einen `NARRATOR` |
| `NARRATOR_SET_VOICE(narrator, wav, transcript, language = "german")` | wen es nachahmt; gilt für alles, was danach kommt |
| `NARRATOR_SPEAK(narrator, text)` | stellt einen Text an; liefert die Nummer des Auftrags |
| `NARRATOR_DONE(narrator, job)` | ob der Auftrag fertig ist, gelungen oder nicht |
| `NARRATOR_TAKE(narrator, job)` | holt den Ton eines fertigen Auftrags, einmal; ein misslungener ist ein Fehler |
| `NARRATOR_PENDING_COUNT(narrator)` | wie viele Aufträge noch offen sind |
| `NARRATOR_CANCEL(narrator)` | vergisst alle Aufträge |
| `NARRATOR_STATE$(narrator)` | `"loading"`, `"ready"` oder `"failed"` |
| `NARRATOR_ERROR$(narrator)` | warum es nicht geht |
| `NARRATOR_DEVICE$(narrator)` | die Grafikkarte oder `"CPU"` |
| `NARRATOR_RESTART_COUNT(narrator)` | wie oft es neu starten musste |
| `NARRATOR_FREE(narrator)` | beendet das Sprechprogramm und gibt die Karte frei |
| `NARRATOR_SAMPLE_RATE()` | die Abtastrate des Tons, 24000 |
| `NARRATOR_MODEL_EXISTS(folder)` | ob in dem Ordner ein ganzes Modell liegt |
| `NARRATOR_MODEL_SIZE()` | wie viele Bytes das Laden holt |
| `NARRATOR_DOWNLOAD_START(folder, source = "")` | holt das Modell im Hintergrund |
| `NARRATOR_DOWNLOAD_STATE$()` | `"running"`, `"done"`, `"failed"` oder leer |
| `NARRATOR_DOWNLOAD_PROGRESS()` | wie weit das Laden ist, 0 bis 1 |
| `NARRATOR_DOWNLOAD_ERROR$()` | warum das Laden misslang |
| `NARRATOR_DOWNLOAD_CANCEL()` | hält das Laden an; was da ist, bleibt |

## Umgebungsvariablen

| Name | Wofür |
|---|---|
| `NARRATOR_DEVICE=cpu` | nimmt den Prozessor statt der Grafikkarte |
| `NARRATOR_LOG=1` | schreibt auf stderr, was das Sprechprogramm meldet |
| `NARRATOR_ENGINE` | ein anderes Sprechprogramm (voller Pfad) |
| `NARRATOR_TIMEOUT_MS` | so lange darf es schweigen, bis es als stehen geblieben gilt |

## Lizenz

Der eigene Code des Moduls steht unter MIT oder Apache-2.0 wie Drachenhauch.
Das Sprechprogramm enthält qwentts.cpp und ggml, beide MIT; ihre Texte
stehen in `LICENSE.txt` daneben. Das Modell ist Qwen3-TTS 1.7B von Alibaba
Cloud unter Apache-2.0.
