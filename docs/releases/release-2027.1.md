# Drachenhauch 2027.1

*Die Notizen zu dieser Fassung. Die erste im Takt je Vierteljahr, und sie
kommt früher als der März, weil sie unter Linux eine Sicherheitslücke
schließt. Neu sind das Verschlüsseln, große Downloads im Hintergrund,
Sortieren mit Umlauten, Zeitzonen und Boards mit eigenem USB-Anschluss unter
Windows. Eine `CONST` in einem Unterprogramm gilt jetzt wirklich nur dort.*

## Was sich für bestehende Programme ändert

* **Eine `CONST` in einer SUB, FUNCTION oder Methode gilt nur dort** (#761).
  In Wahrheit war sie global: Gab es den Namen schon als Variable oder
  Konstante, wurde sie still übergangen, und das Unterprogramm rechnete mit
  dem fremden Wert. Mit einem berechneten Wert (`CONST N = x * 2`) behielt sie
  für immer den vom ersten Aufruf. Jetzt verdeckt sie Globales wie ein `DIM`
  und wird bei jedem Aufruf neu bestimmt. Abhilfe, wenn ein Programm sie
  auch anderswo liest: auf oberster Ebene anlegen.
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

## Neu in dieser Fassung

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

* **Sicherheit, nur Linux:** Eine einzige Nachricht eines anderen Programms
  konnte ein laufendes Programm vom D-Bus abschneiden (`zbus`,
  RUSTSEC-2026-0724). Danach antworteten das Symbol im Infobereich und der
  Anschluss an den Bildschirmleser nicht mehr. Auch der Speicher ließ sich
  so füllen oder das Programm beenden (`zbus` und `zvariant`,
  RUSTSEC-2026-0740 und -0741). Behoben mit zbus 5.19.2 und zvariant 5.15.2.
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
  in Bildpunkten keine ganze Zahl war (`PDF_DASH(p, 2.2)`, #766).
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

## Unter der Haube

**Zahlen.** 3000 Befehle der Laufzeit (2971) in 57 Modulen, dazu 17 eigene
Module mit 979 Befehlen (13 mit 624); 244 Beispiele auf der obersten Ebene
von `examples/` (242), **7098 Fälle in 584 Prüfsammlungen** (6846 in 571) und
1647 Rust-Testfunktionen (1556).

* Die Linux-Pakete und -Module werden auf Ubuntu 24.04 gebaut und laufen ab
  glibc 2.39 (#739).
* raylib-Anbindung 6.4.2, Cranelift 0.139, rusqlite 0.44, dazu rund 100
  aufgefrischte Crates (#743).
* Die CI fährt die Rust-Tests mit Grafik jetzt mit (#738).

## Was offen bleibt

* Bluetooth-Meldungen (`BT_SUBSCRIBE`) sind ohne echtes Gerät geprüft.
* Ein `ENUM` in einem Unterprogramm wird weiter global angelegt.
* Unter macOS liest `TRASH_SIZE`/`TRASH_COUNT` den Papierkorb nur mit
  „Festplattenvollzugriff“; zurückholen kann `FILE_TRASH_RESTORE` dort nur,
  was ein Drachenhauch-Programm selbst weggeworfen hat.
* Den MCP-Server prüft das Protokoll, nicht jeder Assistent einzeln.
* Die GTK-Laufzeit für Windows liegt keinem Paket bei (Lizenzfrage).
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).

Die nächste Fassung, 2027.2, ist für März geplant. Bis dahin steht Neues jede
Woche in der [Vorschau](../stabilitaet.md).
