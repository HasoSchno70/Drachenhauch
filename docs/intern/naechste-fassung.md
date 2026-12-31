# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Die Abschnitte heißen
wie dort: was bestehende Programme ändert, gehört in den ersten. Die
wöchentliche Vorschau verweist auf diese Seite, darum steht alles auch
englisch da ([English below](#for-the-notes-of-the-next-version)).

Was bis 2026.62 hier stand, ist in die Notizen der jeweiligen Fassung
(`docs/releases/`) eingegangen; die volle Liste steht in der Geschichte
dieser Datei (git). Stand: `main` bis #749 (2026-12-23).

## Was sich für bestehende Programme ändert

* **Ein Feld, das zweimal in einer Klasse steht, ist ein Fehler** (#742).
  `DIM a AS INTEGER` und weiter unten `DIM a AS STRING` in derselben CLASS
  oder demselben STRUCT teilten sich still einen Platz, und der spätere Typ
  galt. Jetzt nennt die Meldung beide Zeilen. Abhilfe: eine der beiden
  streichen.
* **Eine Unterklasse darf ein geerbtes Feld nicht mit anderem Typ anlegen**
  (#742). Beide teilten sich einen Platz mit dem Typ der Unterklasse, und
  die Methoden der Elternklasse rechneten falsch oder brachen erst beim
  Laufen ab. Mit demselben Typ bleibt es erlaubt. Abhilfe: das Feld anders
  nennen oder die Zeile streichen.
* **Ein Feld heißt nicht wie eine SUB, FUNCTION oder PROPERTY derselben
  Klasse** (#744). `x.a` war das Feld und `x.a()` die Methode; als Rückruf
  ohne Klammern kam der Wert des Feldes. Neben einer PROPERTY sahen die
  Methoden der Klasse das Feld und alle anderen die PROPERTY. Abhilfe: das
  Feld umbenennen, hinter einer PROPERTY üblich mit Unterstrich (`_stand`).
  Über die Vererbung bleibt es erlaubt.
* **Windows druckt in den Schriften des PDFs** (#713). `PDF_PRINT` nahm für
  `sans`, `serif` und `mono` Arial, Times New Roman und Courier New, und
  für eine mit `PDF_FONT_LOAD` geladene Schrift Arial. Jetzt sieht das
  Papier aus wie die Datei. In einer Datei aus „Microsoft Print to PDF“
  lässt sich Text in einer Schrift, die nicht in Windows installiert ist
  (auch in den eingebauten), nicht mehr suchen; dafür ist `PDF_SAVE` da.
* **Ein Render-Ziel, das sich selbst zeichnet, ist ein Fehler** (#737).
  Bisher tat `RENDERTARGET_DRAW` dort still nichts; jetzt meldet es
  `RENDERTARGET_END`. Abhilfe: ein zweites Ziel dazwischen.
* **`URL_OPEN` meldet, wenn sich die Adresse nicht öffnen lässt** (#709).
  Das ist ein Fehler, den `TRY` fängt; bisher geschah nichts. Adressen mit
  `'` oder `"` gehen jetzt auf statt übergangen zu werden. Ist
  `DHRT_NO_INPUT` gesetzt, wird nur geprüft und nichts geöffnet, wie bei
  `DOC_OPEN`.
* **`MODULE_AVAILABLE` ist `FALSE`, wenn ein eigenes Modul zwar da ist, aber
  nicht lädt** (#739). Bisher war es `TRUE`, und das Programm startete trotz
  `OPTIONAL` nicht. Jetzt läuft es ohne das Modul weiter, und eine Warnung
  nennt den Grund.
* **`SERIAL_OPEN` und `FIRMATA_OPEN` schalten DTR und RTS an, auch unter
  Windows** (#693). Bis 2026.62 blieb DTR dort aus. Ein klassischer UNO (R3,
  Nano) startet darum jetzt auch unter Windows beim Öffnen neu und hört erst
  nach etwa zwei Sekunden zu. Abhilfe: nach dem Öffnen kurz warten.
* **`MONAT` in einem Muster von `TIME_FORMAT$` ist jetzt der Name des
  Monats.** Wer das Wort in Großbuchstaben wörtlich im Muster hatte, setzt es
  mit `+` davor. `Monat` bleibt Text.
* **`SERIAL_WRITE` und `SERIAL_WRITE_BYTES` schicken alles und warten
  darauf.** Bisher endete ein Aufruf mit der Lesefrist aus `SERIAL_TIMEOUT`;
  bei 9600 Baud kamen von 50000 Bytes 210 an, und nur der Rückgabewert sagte
  es. Ein Programm, das den Rest selbst nachschickt, läuft unverändert. Wer
  viel auf einmal schickt und dabei zeichnet, teilt es in Stücke.

## Neu

**Verschlüsseln** ([Handbuch](../builtins-core.md)): `CRYPTO_ENCRYPT_TEXT$`
und `CRYPTO_ENCRYPT` verschlüsseln Texte und Bytes mit einem Passwort oder
einem Schlüssel, `CRYPTO_DECRYPT_TEXT$` und `CRYPTO_DECRYPT` machen es
rückgängig. `CRYPTO_KEY` macht aus einem Passwort einen Schlüssel für viele
Nachrichten.

**Große Downloads** ([Handbuch](../module-html.md)): `HTTP_DOWNLOAD_START`
lädt im Hintergrund auf die Platte, `HTTP_RECEIVED` und `HTTP_TOTAL` nennen
den Fortschritt, auch bei `HTTP_GET_START`. `HTTP_CANCEL` hält die
Übertragung jetzt wirklich an. Eine Zieldatei erscheint erst, wenn sie ganz
da ist, auch bei `HTTP_DOWNLOAD`. Ein fertiger Auftrag im Hintergrund weckt
`WINDOW_WAIT_EVENTS`.

**Sortieren für Menschen** ([Handbuch](../builtins-core.md)):
`ARRAY_SORT_NATURAL` stellt `Öl` zu `O` und `Datei 9` vor `Datei 10`,
`TEXT_COMPARE` vergleicht zwei Texte so. `SORT` bleibt, wie es ist.

**Datum** ([Handbuch](../module-zeit.md)): Monatsnamen (`MONAT`, `%b`, `%B`),
Kalenderwoche (`%V` mit `%G`, `TIME_PART(t, "woche")`) und Tag im Jahr (`%j`).
`TIME_TO_ZONE` und `TIME_FROM_ZONE` rechnen zwischen Zeitzonen um, samt
Sommerzeit.

**Eigene Adresse im Netz** ([Handbuch](../module-net.md)): `NET_LOCAL_IP$`
und `NET_LOCAL_IPS`, etwa für „Verbinde dich mit 192.168.0.7“.

**Sprache** ([Handbuch](../sprache.md)), alles #741:

* `DIM x, y AS FLOAT` legt auch in CLASS und STRUCT für jeden Namen ein Feld
  an. Bis 2026.62 legte so eine Zeile still gar kein Feld an.
* Die Größe eines Feldes darf eine globale `CONST` oder eine Rechnung daraus
  sein: `DIM pegel[STIMMEN * 2] AS FLOAT`.
* `CONTINUE FOR`, `CONTINUE WHILE`, `CONTINUE DO` und `CONTINUE REPEAT`,
  solange die Art zur innersten Schleife passt.
* Kommazahlen ohne führende Null: `.5`, `-.25`.

**Serielle Schnittstelle** ([Handbuch](../module-serial.md), #693): Boards
mit eigenem USB-Anschluss (UNO R4, Leonardo, Micro, ESP32-S3, Raspberry Pi
Pico) antworten jetzt auch unter Windows. `SERIAL_SET_DTR` und
`SERIAL_SET_RTS` schalten die beiden Steuerleitungen von Hand,
`SERIAL_GET_DTR` und `SERIAL_GET_RTS` fragen sie ab. `SERIAL_PORT_ID$`,
`SERIAL_PORT_PRODUCT$` und `SERIAL_PORT_SERIAL$` sagen, welches Board an
einem Port hängt, etwa „Arduino MKR WiFi 1010“ an COM3.

**Bluetooth-Meldungen** ([Handbuch](../module-bt.md)): `BT_SUBSCRIBE`
bestellt die Werte, die ein Gerät von sich aus schickt (Pulsgurt,
Temperaturfühler), `BT_NEXT` holt sie ab. Ohne echtes Gerät geprüft.

**WLAN mit WPA3** ([Handbuch](../module-wifi.md)): `WIFI_CONNECT` meldet sich
unter Windows auch an Netzen an, die WPA3 verlangen.

**PDF in freien Maßen** ([Handbuch](../module-pdf.md), #705):
`PDF_NEW("125x190")` legt ein Taschenbuch an, Breite mal Höhe in
Millimetern, je Seite 1 bis 5080.

**Render-Ziel in Render-Ziel** ([Handbuch](../builtins-grafik.md), #737):
`RENDERTARGET_DRAW` zeichnet jetzt auch in ein anderes Ziel, etwa eine
Minikarte in eine Szene, die danach durch einen Shader geht. Zeichnen sich
zwei Ziele gegenseitig, entstehen Rückkopplungen.

**Bilder ohne OpenGL** ([Handbuch](../module-imgfx.md), #725): Auf einem
Rechner ohne passendes OpenGL oder ohne Bildschirm rechnet dhrt Laden,
Speichern, Skalieren, Zuschneiden und Kopieren von Bildern und die
PDF-Vorschau im Speicher. Bisher war dort jedes Bild ein Fehler.
`PDF_PREVIEW` braucht nirgends mehr ein `SCREEN` (#713).

**Rechtschreibung** ([Handbuch](../module-gui.md), #704): `SPELL_LOAD` liest
Wörterbücher in ihrem eigenen Zeichensatz, also auch das deutsche von
LibreOffice. Mit einem Hunspell-Wörterbuch meldet `SPELL_ERRORS` „bzw.“,
„Lese- und“, „geht’s“ und Adressen nicht mehr als Fehler.

**Vorschau** ([Stabilität](../stabilitaet.md), #702): Jede Woche erscheint
ein Vorab-Release aus `main`. `dhrt --version` nennt dort Datum und Commit.

**Eigene Module** erscheinen unabhängig von der Fassung. Seit 2026.62 neu:
`grammar` (deutsche Grammatik), `narrator` (Vorlesen mit Qwen3-TTS), `vault`
(Texte, Dateien und Datenbanken hinter einem Passwort) und `audioenc` (MP3
und Opus schreiben). `gtk` und `gtk4` sind von gut 60 auf gut 200 Befehle
gewachsen.

**Beispiel Tiefenlicht** (`examples/tiefenlicht/`, #740): viereinhalb Minuten
Trance mit acht Szenen. Jeder Ton und jedes Bild wird gerechnet, keine
Aufnahme, kein fertiges Bild.

**Beispiel Sandklang** (`examples/sandklang/`): viereinhalb Minuten Techno für
Kopfhörer. Drei Stimmen kreisen um den Kopf, und die drei Lichter im Bild sind
genau dort, wo man sie hört. Auch hier ist jeder Ton und jedes Bild gerechnet.

**Beispiele für SVG** (#748): `examples/svg_zoom.dh` vergrößert ein SVG neben
einer Punkte-Kopie, `examples/svg_gui.dh` nimmt es in die Oberfläche,
`examples/svg_datei/` liest es aus einer Datei, und `examples/svg_studio/`
ist ein Studio-Projekt damit.

**Circuit Runner** (`spiele/circuitrunner/`, #734): Wände, Fallen, Eis,
Knöpfe, Teleporter und Monster folgen dem MS-Regelwerk, Lösungen lassen sich
je Spielschritt festhalten, und die Oberfläche ist neu.

## Behoben

* **Ein Absturz endet unter Windows nicht mehr stumm.** Es blieb nur der
  Rückgabewert -1073741819. Jetzt steht da, in welcher Datei es geschah, und
  wenn der Arbeitsspeicher ausgegangen ist, steht das dabei. Ein Programm
  ohne Konsole zeigt dieselbe Meldung in einem Fenster.
* Kommazahlen aus JSON kommen genau zurück, auch aus Spielständen
  (`SAVE_LOAD`). Gut jede zehnte lag um eine letzte Stelle daneben (#737).
* `END` direkt vor `END SELECT` im `CASE ELSE` geht (#741).
* „Methode … ist mehrfach deklariert“ nennt die Zeile (#741).
* `PDF_PREVIEW` zeigt Ligaturen ganz: „Hoffmann“ statt „Hof mann“ (#721).
* `PDF_PREVIEW` hing bei den meisten gestrichelten Linien, deren Strichlänge
  in Bildpunkten keine ganze Zahl war (`PDF_DASH(p, 2.2)`).
* `AUTOMATION_PLAY` meldet eine Tastennummer, die es nicht gibt, statt das
  Programm abstürzen zu lassen (#733).
* `URL_OPEN` öffnet Adressen auch in einer Laufzeit ohne Grafik (#709).
* `MIC_START` gab bei einer kaputten `DHRT_MICROPHONE`-Datei der
  Sprachausgabe die Schuld (#738).
* `dhrt test`: zwei gleichnamige Sammlungen in verschiedenen Ordnern
  überschrieben sich die Dateien (#716, #717).
* `dhrt test`: die Zeitgrenze eines Falls zählt erst, wenn er einen freien
  Platz hat. Bisher zählte das Warten mit, und in einem großen Lauf fiel ab
  und zu ein gesunder Fall mit „Zeitgrenze … ueberschritten“.
* Der Befehl zum Holen eines Moduls nennt überall `--als <name>`; ohne das
  fand `IMPORT` das Modul nicht (#736).
* Verschachtelte Reiter (`GUI_TABCONTROL` in `GUI_TABCONTROL`): die Seite
  eines inneren Reiterwerks lag unsichtbar über den anderen Seiten des
  äußeren und nahm ihnen die Klicks. Dasselbe galt für die Kinder eines
  rollenden Panels auf einer hinteren Seite; `GUI_SHOWN` meldet sie dort
  jetzt als nicht zu sehen (#749).
* Studio: ein Projekt, das `studioDbPfad$` nur mit dem Dateinamen ruft,
  startet wieder. Seit 2026.53 verlangte die Funktion einen zweiten
  Parameter (#749).
* Die Demos Nachtflug und Lichterglanz (`examples/`) brachen mitten in der
  Musik ab, mit der Meldung, die Lautstärke gehe nur bis 1 (seit 2026.54).
* **`NET_UDP_SEND` an `255.255.255.255`** ging nicht hinaus (Windows-Fehler
  10013). Der Rundruf findet Mitspieler und Geräte im eigenen Netz
  ([Handbuch](../module-net.md)).
* **Programme im Browser laufen im Takt des Bildschirms.** `FLIP` und
  `QUITREQUESTED()` warteten dort je Bild über einen groben Zeitgeber: 60
  Bilder in der Sekunde wurden 32 bis 54. `SETFPS(n)` gilt weiter, `SETFPS(0)`
  nimmt jedes Bild des Bildschirms.
* **`rust/build_wasm.py` läuft auch mit cargo 1.100 durch**, und die `.wasm`
  nennt keine Ordner des Rechners mehr, auf dem sie gebaut wurde (darin stand
  der Name des Benutzerkontos).
* **Nachtflug und Lichterglanz:** Im Licht der Szenenwechsel standen schwarze
  Punkte, am deutlichsten bei der Erde und beim Adventskranz.
* **Sicherheit, nur Linux:** Eine einzige Nachricht eines anderen Programms
  konnte ein laufendes Programm vom D-Bus abschneiden (`zbus`,
  RUSTSEC-2026-0724). Danach antworteten das Symbol im Infobereich und der
  Anschluss an den Bildschirmleser nicht mehr. Auch der Speicher ließ sich
  so füllen oder das Programm beenden (`zbus` und `zvariant`,
  RUSTSEC-2026-0740 und -0741). Behoben mit zbus 5.19.2 und zvariant 5.15.2.

## Unter der Haube

* Die Linux-Pakete und -Module werden auf Ubuntu 24.04 gebaut und laufen ab
  glibc 2.39 (#739).
* raylib-Anbindung 6.4.2, Cranelift 0.139, rusqlite 0.44, dazu rund 100
  aufgefrischte Crates (#743).
* Die CI fährt die Rust-Tests mit Grafik jetzt mit (#738).
* Zahlen erst zur Fassung nachmessen. Stand jetzt: 2975 Befehle (2971),
  244 Beispiele (242), 7005 Fälle in 579 Prüfsammlungen (6846 in 571), 1626
  Rust-Testfunktionen (1556).

---

# For the notes of the next version

A collecting place until the version gets its notes. State: `main` up to
#749 (2026-12-23).

## What changes for existing programs

* **A field declared twice in one class is an error** (#742). `DIM a AS
  INTEGER` and further down `DIM a AS STRING` in the same CLASS or STRUCT
  silently shared one slot, and the later type won. The message now names
  both lines. Remedy: remove one of them.
* **A subclass may not declare an inherited field with another type**
  (#742). Both shared one slot with the type of the subclass, and the
  methods of the parent class calculated wrongly or only stopped at run
  time. With the same type it stays allowed. Remedy: rename the field or
  remove the line.
* **A field may not have the name of a SUB, FUNCTION or PROPERTY of the same
  class** (#744). `x.a` was the field and `x.a()` the method; as a callback
  without parentheses the value of the field came. Next to a PROPERTY, the
  methods of the class saw the field and everybody else the PROPERTY.
  Remedy: rename the field, behind a PROPERTY usually with an underscore
  (`_stand`). Across inheritance it stays allowed.
* **Windows prints in the fonts of the PDF** (#713). `PDF_PRINT` used Arial,
  Times New Roman and Courier New for `sans`, `serif` and `mono`, and Arial
  for a font loaded with `PDF_FONT_LOAD`. Paper now looks like the file. In
  a file from "Microsoft Print to PDF", text in a font that is not installed
  in Windows (the built-in ones included) can no longer be searched; that is
  what `PDF_SAVE` is for.
* **A render target that draws itself is an error** (#737). So far
  `RENDERTARGET_DRAW` silently did nothing there; now `RENDERTARGET_END`
  reports it. Remedy: a second target in between.
* **`URL_OPEN` reports when the address cannot be opened** (#709). `TRY`
  catches that error; so far nothing happened. Addresses with `'` or `"` now
  open instead of being skipped. With `DHRT_NO_INPUT` set, the address is
  only checked and nothing opens, as with `DOC_OPEN`.
* **`MODULE_AVAILABLE` is `FALSE` when an own module is there but does not
  load** (#739). So far it was `TRUE`, and the program did not start in
  spite of `OPTIONAL`. Now it runs on without the module, and a warning
  names the reason.
* **`SERIAL_OPEN` and `FIRMATA_OPEN` switch DTR and RTS on, on Windows too**
  (#693). Up to 2026.62 DTR stayed off there. A classic UNO (R3, Nano)
  therefore now restarts on opening on Windows as well and only listens after
  about two seconds. Remedy: wait briefly after opening.
* **`MONAT` in a pattern of `TIME_FORMAT$` is now the name of the month.** If
  you had the word in capitals as literal text in the pattern, put it in front
  with `+`. `Monat` stays text.
* **`SERIAL_WRITE` and `SERIAL_WRITE_BYTES` send everything and wait for
  it.** Until now a call ended with the read limit from `SERIAL_TIMEOUT`; at
  9600 baud 210 of 50000 bytes arrived, and only the return value said so. A
  program that sends the rest itself runs unchanged. If you send a lot at
  once while drawing, split it into pieces.

## New

**Encrypting** ([manual](../en/builtins-core.md)): `CRYPTO_ENCRYPT_TEXT$` and
`CRYPTO_ENCRYPT` encrypt texts and bytes with a password or a key,
`CRYPTO_DECRYPT_TEXT$` and `CRYPTO_DECRYPT` undo it. `CRYPTO_KEY` turns a
password into a key for many messages.

**Large downloads** ([manual](../en/module-html.md)): `HTTP_DOWNLOAD_START`
downloads to disk in the background, `HTTP_RECEIVED` and `HTTP_TOTAL` tell the
progress, for `HTTP_GET_START` too. `HTTP_CANCEL` now really stops the
transfer. A target file only appears once it is complete, with
`HTTP_DOWNLOAD` as well. A finished job in the background wakes
`WINDOW_WAIT_EVENTS`.

**Sorting for people** ([manual](../en/builtins-core.md)):
`ARRAY_SORT_NATURAL` puts `Öl` next to `O` and `Datei 9` before `Datei 10`,
`TEXT_COMPARE` compares two texts that way. `SORT` stays as it is.

**Dates** ([manual](../en/module-zeit.md)): month names (`MONAT`, `%b`, `%B`),
calendar week (`%V` with `%G`, `TIME_PART(t, "week")`) and day of the year
(`%j`). `TIME_TO_ZONE` and `TIME_FROM_ZONE` convert between time zones,
including daylight saving time.

**Your own network address** ([manual](../en/module-net.md)): `NET_LOCAL_IP$`
and `NET_LOCAL_IPS`, for example for "Connect to 192.168.0.7".

**Language** ([manual](../en/sprache.md)), all #741:

* `DIM x, y AS FLOAT` creates one field per name in CLASS and STRUCT too. Up
  to 2026.62 such a line silently created no field at all.
* The size of a field may be a global `CONST` or a calculation from it:
  `DIM pegel[STIMMEN * 2] AS FLOAT`.
* `CONTINUE FOR`, `CONTINUE WHILE`, `CONTINUE DO` and `CONTINUE REPEAT`, as
  long as the kind matches the innermost loop.
* Decimals without a leading zero: `.5`, `-.25`.

**Serial port** ([manual](../en/module-serial.md), #693): boards with their
own USB port (UNO R4, Leonardo, Micro, ESP32-S3, Raspberry Pi Pico) now
answer on Windows too. `SERIAL_SET_DTR` and `SERIAL_SET_RTS` switch the two
control lines by hand, `SERIAL_GET_DTR` and `SERIAL_GET_RTS` query them.
`SERIAL_PORT_ID$`, `SERIAL_PORT_PRODUCT$` and `SERIAL_PORT_SERIAL$` tell which
board is on a port, such as "Arduino MKR WiFi 1010" on COM3.

**Bluetooth notifications** ([manual](../en/module-bt.md)): `BT_SUBSCRIBE`
subscribes to the values a device sends on its own (heart rate strap,
temperature sensor), `BT_NEXT` fetches them. Tested without a real device.

**Wi-Fi with WPA3** ([manual](../en/module-wifi.md)): on Windows
`WIFI_CONNECT` now also joins networks that require WPA3.

**PDF in free sizes** ([manual](../en/module-pdf.md), #705):
`PDF_NEW("125x190")` creates a paperback, width by height in millimetres, 1
to 5080 per side.

**Render target into render target** ([manual](../en/builtins-grafik.md),
#737): `RENDERTARGET_DRAW` now draws into another target too, for example a
minimap into a scene that goes through a shader afterwards. Two targets that
draw each other give feedback effects.

**Images without OpenGL** ([manual](../en/module-imgfx.md), #725): on a
machine without suitable OpenGL or without a screen, dhrt loads, saves,
scales, crops and copies images and renders the PDF preview in memory. So
far every image was an error there. `PDF_PREVIEW` no longer needs a `SCREEN`
anywhere (#713).

**Spelling** ([manual](../en/module-gui.md), #704): `SPELL_LOAD` reads
dictionaries in their own character set, so the German one from LibreOffice
works too. With a Hunspell dictionary, `SPELL_ERRORS` no longer reports
"bzw.", "Lese- und", "geht’s" and addresses as errors.

**Preview** ([stability](../en/stabilitaet.md), #702): a pre-release built
from `main` comes out every week. `dhrt --version` names its date and commit.

**Own modules** come out independently of the version. New since 2026.62:
`grammar` (German grammar), `narrator` (reading aloud with Qwen3-TTS),
`vault` (texts, files and databases behind a password) and `audioenc`
(writing MP3 and Opus). `gtk` and `gtk4` have grown from a good 60 to a good
200 commands.

**Example Tiefenlicht** (`examples/tiefenlicht/`, #740): four and a half
minutes of trance with eight scenes. Every sound and every picture is
computed, no recording, no ready-made image.

**Example Sandklang** (`examples/sandklang/`): four and a half minutes of
techno for headphones. Three voices circle your head, and the three lights in
the picture are exactly where you hear them. Here too every sound and every
picture is computed.

**Examples for SVG** (#748): `examples/svg_zoom.dh` enlarges an SVG next to a
bitmap copy, `examples/svg_gui.dh` takes it into the user interface,
`examples/svg_datei/` reads it from a file, and `examples/svg_studio/` is a
Studio project with it.

**Circuit Runner** (`spiele/circuitrunner/`, #734): walls, traps, ice,
buttons, teleporters and monsters follow the MS ruleset, solutions can be
recorded per game step, and the user interface is new.

## Fixed

* **A crash on Windows is no longer silent.** All that was left was the exit
  code -1073741819. Now it says in which file it happened, and if memory ran
  out, it says so too. A program without a console shows the same message in
  a window.
* Decimals from JSON come back exactly, from saved games (`SAVE_LOAD`) too.
  More than one in ten was off by one last digit (#737).
* `END` right before `END SELECT` in `CASE ELSE` works (#741).
* The message about a method declared twice names the line (#741).
* `PDF_PREVIEW` shows ligatures completely: "Hoffmann" instead of "Hof mann"
  (#721).
* `PDF_PREVIEW` hung on most dashed lines whose dash length was not a whole
  number of pixels (`PDF_DASH(p, 2.2)`).
* `AUTOMATION_PLAY` reports a key number that does not exist instead of
  crashing the program (#733).
* `URL_OPEN` opens addresses in a runtime without graphics too (#709).
* `MIC_START` blamed the speech output for a broken `DHRT_MICROPHONE` file
  (#738).
* `dhrt test`: two collections of the same name in different folders
  overwrote each other's files (#716, #717).
* `dhrt test`: the time limit of a case starts once it has a free slot.
  Waiting used to count, so in a large run a sound case failed now and then
  with "Zeitgrenze … ueberschritten".
* The command for fetching a module names `--als <name>` everywhere; without
  it `IMPORT` did not find the module (#736).
* Nested tabs (`GUI_TABCONTROL` inside `GUI_TABCONTROL`): the page of an
  inner tab control lay invisibly over the other pages of the outer one and
  took their clicks. The same went for the children of a scrolling panel on
  a page in the back; `GUI_SHOWN` now reports them as not shown there (#749).
* Studio: a project that calls `studioDbPfad$` with the file name only starts
  again. Since 2026.53 the function required a second parameter (#749).
* The demos Nachtflug and Lichterglanz (`examples/`) stopped in the middle of
  the music, reporting that the volume only goes up to 1 (since 2026.54).
* **`NET_UDP_SEND` to `255.255.255.255`** did not go out (Windows error
  10013). The broadcast finds players and devices on your own network
  ([manual](../en/module-net.md)).
* **Programs in the browser run at the pace of the screen.** `FLIP` and
  `QUITREQUESTED()` each waited on a coarse timer there: 60 frames per second
  became 32 to 54. `SETFPS(n)` still applies, `SETFPS(0)` takes every frame of
  the screen.
* **`rust/build_wasm.py` also completes with cargo 1.100**, and the `.wasm` no
  longer names folders of the computer it was built on (the name of the user
  account was in there).
* **Nachtflug and Lichterglanz:** black dots stood in the light of the scene
  changes, most clearly at the Earth and the Advent wreath.
* **Security, Linux only:** a single message from another program could cut a
  running program off from D-Bus (`zbus`, RUSTSEC-2026-0724). After that the
  tray icon and the connection to the screen reader no longer answered. It
  could also fill up the memory or end the program (`zbus` and `zvariant`,
  RUSTSEC-2026-0740 and -0741). Fixed with zbus 5.19.2 and zvariant 5.15.2.

## Under the hood

* The Linux packages and modules are built on Ubuntu 24.04 and run from
  glibc 2.39 on (#739).
* raylib binding 6.4.2, Cranelift 0.139, rusqlite 0.44, and about 100
  refreshed crates (#743).
* CI now also runs the Rust tests that need graphics (#738).
* Measure the numbers again for the version. As of now: 2975 commands (2971),
  244 examples (242), 7005 cases in 579 test collections (6846 in 571), 1626
  Rust test functions (1556).
