# Änderungsprotokoll

Was sich in jeder Fassung für **bestehende Programme** ändert, die neueste
zuerst -- gesammelt aus den Notizen der Fassungen. Was fest bleibt und was
sich ändern darf, sagt [Stabilität](stabilitaet.md).

*Erzeugt mit `dhrt doku aenderungen` aus `docs/releases/`; Änderungen gehören
in die Notizen, nicht hierher.*

## 2027.1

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

[Alle Notizen zu 2027.1](releases/release-2027.1.md)

## 2026.62

* **Fotos stehen nach ihrer EXIF-Ausrichtung aufrecht.** `LOADIMAGE`/
  `IMAGE_LOAD` und `IMAGE_FROM_BUFFER` drehen und spiegeln ein Foto so, wie
  es seine EXIF-Angabe `orientation` verlangt -- ein Hochkant-Foto vom
  Handy lag bis 2026.61 quer. Breite und Höhe sind dann vertauscht. Wer
  selbst nach `IMAGE_EXIF$(pfad, "orientation")` gedreht hat, dreht jetzt
  doppelt: die eigene Drehung streichen oder `IMAGE_SET_AUTO_ORIENT(FALSE)`
  setzen. HEIC ist ausgenommen: Das drehte Windows schon immer selbst (nach
  der Angabe `irot` im Container); wer es zusätzlich nach EXIF dreht, dreht
  es doppelt.
* **Die Release-Seite einer Fassung trägt keine Modul-Zips mehr.** Bis
  2026.61 hingen dort die eigenen Module (`drachenhauch-modul-*.zip`) noch
  einmal an. Ihr Zuhause sind die Releases `modul-<name>` mit fester
  Adresse, auf die Paketverzeichnis, Handbuch und Beispiele schon seit
  2026.60 zeigen; `dhrt paket hole` ändert sich nicht.

[Alle Notizen zu 2026.62](releases/release-2026.62.md)

## 2026.61

* **`RANDOMIZE` mit gerader Saat liefert eine andere Folge.** Bisher
  machte `RANDOMIZE` jede Saat ungerade, darum lieferten `RANDOMIZE(102)`
  und `RANDOMIZE(103)` dieselben Zahlen. Jetzt geht die Saat unverändert
  ein: ungerade Saaten liefern dieselbe Folge wie bisher, gerade eine neue.
  Wer mit einer festen, geraden Saat ein Level oder eine Prüfung
  nachbaut, bekommt andere Zahlen.
* **`DIR_LIST` rekursiv: gesperrte Ordner und Links.** Ein Unterordner, den
  man nicht lesen darf, bricht die Liste nicht mehr ab, er fehlt nur darin;
  ein Fehler ist nur noch ein gesperrter Ordner ganz oben. Links und
  Junctions werden nicht mehr betreten (unter Windows lief man sonst im
  Kreis, etwa über „Application Data“). Ein Link auf eine Datei zählt als
  Datei. Das gilt auch für `DIR_LIST_REC`.
* **`GUI_CHANGED` an Tabellen meldet jede Änderung einer Zelle** durch die
  Bedienung: das Häkchen per Klick oder Leertaste, Entf auf einem Bereich
  und das Ende einer Bearbeitung mit neuem Wert. Bisher blieb etwa der
  zweite Klick auf das Häkchen derselben Zeile stumm. Wer `GUI_CHANGED`
  einer Tabelle nur als „neue Zeile gewählt“ gelesen hat, bekommt jetzt
  mehr Meldungen.
* **Exportierte Fensterprogramme haben unter Windows kein Konsolenfenster
  mehr.** `dhrt --export` legt das fest: Ein Programm mit `SCREEN`, gui, ui,
  g3d, Tray oder `WINDOW_OPEN` wird ein Fensterprogramm, alles andere ein
  Konsolenprogramm. Was so ein Fensterprogramm mit `PRINT` ausgibt, sieht
  man darum nicht mehr; `--konsole` (`--console`) holt das Fenster zurück,
  `--fenster` (`--window`) erzwingt das Gegenteil.
* **Schrift sieht beim Verkleinern anders aus, schärfer.** Bisher wurde
  eine Schrift in ihrer Ladegröße gebacken und für jede andere Größe
  skaliert; jetzt werden die Zeichen in der Größe nachgebacken, in der sie
  erscheinen, und auf ganze Pixel gesetzt. `TEXT_WIDTH` und alle Layouts
  bleiben gleich, einzelne Punkte eines Bildschirmfotos nicht.
  `DHRT_NO_SHARP_TEXT=1` schaltet zurück.
* **HTTP: Meldungen bei Netzfehlern.** Die `HTTP_*`-Befehle laufen über
  ureq 3 statt ureq 2. Was ureq zu einem Fehler sagt (englisch, nach der
  URL), hat darum einen anderen Wortlaut; unverändert bleiben der Befehl
  vorn, die URL und die Hinweise „keine Verbindung: …“ und „keine Antwort
  in der Zeitgrenze (HTTP_TIMEOUT)“. Eine URL ohne `http://` oder
  `https://` meldet jetzt `ungueltige URL '…' -- erwartet eine Adresse mit
  http:// oder https://` statt `Bad URL: failed to parse URL: …`. Wer den
  Text einer solchen Meldung vergleicht, prüft besser mit `INSTR` auf den
  Hinweis.

[Alle Notizen zu 2026.61](releases/release-2026.61.md)

## 2026.60

* **Audio: eine Wiederholung bleibt, wo sie war.** `AUDIO_PLAY(ch, 3)` mit
  `AUDIO_SET_PAN` (oder `AUDIO_PAN`, `_PAN_POS`, `_PAN_SLIDE`) klang bisher
  nur beim ersten Mal an seinem Platz, jede Wiederholung wieder in der Mitte;
  jetzt behält sie ihn wie schon `AUDIO_AUTOPAN`. Neu dazu `AUDIO_GET_PAN(ch)`:
  wo der zuletzt gestartete Klang steht (-1 .. 1), auch mitten in einer
  Wanderung oder einem Pendel.
* **Bilder: weich vergrößern ohne Mipmaps.** `IMAGE_SET_SMOOTH(image, on)`
  und `IMAGE_GET_SMOOTH(image)`; bisher ging das nur über `IMAGE_MIPMAPS`.
  Behoben dabei: Schrieb die Leinwand (`IMAGE_FILL_RECT` & Co.) oder ein
  eigenes Modul in ein Bild ohne Alpha, verlor es Mipmaps und Glättung.
* **Eigene Module: Schnittstelle 4.** Module für die Schnittstellen 1 bis 3
  laden weiter. Wer sein Modul mit der neuen Crate `drachenhauch_modul`
  baut: `Wert` hat die Variante `Verweis` dazubekommen -- ein `match` über
  alle Varianten braucht einen Arm `_ =>`.
* **Module erscheinen ohne Fassung.** Die Module aus `rust/module/` liegen
  jetzt unter einer festen Adresse
  (`.../releases/download/modul-<name>/drachenhauch-modul-<name>.zip`).
  Verzeichnis, Handbuch und Beispiele zeigen dorthin; die alten Adressen an
  den Fassungen bleiben, solange es die Fassung gibt. Ein Modul, das man mit
  `dhrt paket` neu holt, ist darum immer der neueste Stand.
* **`dhrt test` sieht die eigene Bibliothek nicht.** Ein Modul oder Paket
  in `~/.drachenhauch/bibliothek` kippte Fälle, die das Fehlen eines Moduls
  prüfen. Ein Fall mit eigenem Benutzerordner sieht seine Bibliothek
  weiter.
* **Modul `score`:** Ein `||` am Ende eines Stücks ist jetzt ein
  Doppelstrich; bisher stand dort immer der Schlussstrich. Wer Seiten setzt
  (`page_height`), bekommt die Zeilen voller Seiten weiter auseinander, und
  wo Klammern einer Wiederholung Bögen und Akkordsymbolen ausweichen, rückt
  das Stück ein paar Pixel tiefer. Pausen von ungerader Länge stehen auf den
  Zählzeiten. Das gilt mit dem Modul ab `modul-score-1`.

[Alle Notizen zu 2026.60](releases/release-2026.60.md)

## 2026.59

* **`CHAR_SET_VX` wirkt jetzt** (Modul `controller`). Bisher überschrieb
  `CHAR_UPDATE` den Wert in jedem Bild, der Stoß blieb ohne Folge. Nun gilt er
  sofort und klingt zur Laufgeschwindigkeit ab (nach 0,1 s etwa die Hälfte; ein
  Stoß von 4 trägt knapp 40 Pixel, eine Wand beendet ihn). Wer den Befehl schon
  aufruft, sieht jetzt eine Wirkung; `CHAR_SET_VX(c, 0)` im Laufen bremst die
  Figur kurz. Ohne `CHAR_SET_VX` ändert sich nichts.
* **Modul `score`:** Ein Auftakt aus einer MusicXML-Datei wird nicht mehr
  mit Pausen zum vollen Takt aufgefüllt; er bleibt ein kurzer Takt, und der
  letzte wird um ihn kürzer. `SCORE_PART_EXTRACT` fasst mehrere Pausentakte zu
  einer Mehrtaktpause zusammen, und `SCORE_EVENTS` nennt bei einem einzeln
  geladenen MusicXML-Teil eines transponierenden Instruments den klingenden Ton.
  Stichnoten (`<cue/>`) aus MusicXML stehen jetzt klein und stumm im Satz; bisher
  wurden sie übersprungen. Beim Abspielen einer MusicXML-Datei zählen jetzt auch
  Wiederholungen mit Anzahl und Klammern für mehrere Durchgänge, und ein rit.
  oder accel. mit gestrichelter Linie ändert das Tempo. Wechselt das Tempo im
  Stück, steht jetzt auch das erste im Notenbild. Das gilt erst mit dem Modul aus
  diesem Release.

[Alle Notizen zu 2026.59](releases/release-2026.59.md)

## 2026.58

* **`OPENDOC` öffnet auch einen Ordner** (Explorer, Finder). Vorher war
  das ein Fehler. Ein Ordner, der ein Programm ist (`.app`), bleibt einer.
* **`MODULE_AVAILABLE` kennt eigene Module:** Die Antwort ist jetzt auch
  dann TRUE, wenn `IMPORT` das Modul vom Programmordner aus fände, es aber
  noch nicht geladen ist.
* **Module `gtk` und `gtk4` brauchen diese Fassung.** Ein Widget hat jetzt
  genau ein Handle: Zweimal `GTK_BUILDER_GET` mit derselben id liefert
  dasselbe (`=` ist TRUE), und nach `GTK_FREE` ist auch das zweite
  freigegeben. Wer bei 2026.57 bleibt, behält die GTK-Module von dort.
* **Eigene Module:** Die Schnittstelle hat die Fassung 3; Module für 1 und
  2 laden weiter. Wer ein Modul gegen die neue Crate `drachenhauch_modul`
  baut und über `Wert` mit `match` ohne `_ =>` geht, ergänzt den Fall
  `Wert::Handle`. Ein Befehl mit einem Parameter ohne Typ, der darüber
  eine Funktion bekam und sie mit `rufe` rief, ist jetzt ein Fehler: Der
  Parameter heißt `fn: FUNCREF`, oder der Befehl steht in `ruft_code!`.

[Alle Notizen zu 2026.58](releases/release-2026.58.md)

## 2026.57

* **Ein Ereignis eines Moduls weckt `WINDOW_WAIT_EVENTS`:** Meldet ein
  eigenes Modul aus seinem Faden ein Ereignis (`MODULE_EVENT_NEXT`), kehrt
  ein wartendes `FLIP` jetzt gleich zurück, statt bis zur Frist zu warten.
  Das zählt nicht als Eingabe: danach wartet `FLIP` gleich wieder, ohne
  die kurze Zeit ohne Warten, die einer Eingabe folgt.
* **`dhrt --export` nimmt die Beilagen eines Moduls mit:** Nennt die
  `paket.json` eines Moduls unter `"beilagen"` Ordner oder Dateien (die
  GTK-Laufzeit für `gtk` und `gtk4`), legt der Export sie neben die Exe.
  Eine fehlende Beilage ist ein Hinweis, ein Pfad mit `..` oder ein
  absoluter Pfad eine Warnung.

[Alle Notizen zu 2026.57](releases/release-2026.57.md)

## 2026.56

* **Mindestfassung:** Nennt die `paket.json` eines Pakets
  `"dhrt": ">= 2026.60"`, holt eine ältere Laufzeit es nicht mehr, und
  `IMPORT` einer Datei aus dem Paket ist ein Fehler mit beiden Nummern. Ein
  Paket ohne `"dhrt"` geht wie bisher.
* **`IMPORT "name"`**, das weder eine Datei noch ein eingebautes Modul
  trifft, sucht jetzt auch eine Bibliothek `name.dll` / `libname.so` /
  `libname.dylib` (ein eigenes Modul), bevor es „Datei nicht gefunden“
  meldet.
* **`IMPORT "x"` nimmt nur eine Datei:** ein Ordner `x` neben dem Programm
  brach bis 2026.55 mit „Zugriff verweigert“ ab -- jetzt gilt das
  eingebaute bzw. eigene Modul.

[Alle Notizen zu 2026.56](releases/release-2026.56.md)

## 2026.55

**Zahlen**

* Zwei INTEGER vergleichen sich exakt (`MIN`, `MAX`, `CLAMP`, `ARRAY_MIN`/
  `ARRAY_MAX`, `SORT`, `=`), auch jenseits von 2^53; `INT`/`FLOOR`/`CEIL`/
  `ROUND` eines INTEGER lassen ihn stehen. `MIN`/`MAX`/`CLAMP`/`WRAP`
  liefern den Typ ihrer Argumente (zwei INTEGER ergeben INTEGER).
* `VAL("&HFFFFFFFFFFFFFFFF")` liest das 64-Bit-Muster (-1), `&O` gibt es
  auch im Quelltext. `MIN MOD -1` ist 0, eine FOR-Schleife bis an den Rand
  von INTEGER endet. Slicing klemmt auch unter 0.
* `HEX$`, `BIN$` und `OCT$` zeigen eine negative Zahl als 64-Bit-Muster wie
  das Literal (`HEX$(-1)` = `FFFFFFFFFFFFFFFF`, bis 2026.54 `-1`);
  `VAL("&H" + HEX$(n))` ergibt wieder `n`.

**Ganze Zahlen nach ihrer Rolle** (`docs/stolpersteine.md`, D5)

* Ein Index oder eine Feldgröße nimmt nur INTEGER, auch in
  `ARRAY_REMOVE_AT`, `ARRAY_INSERT`, `REDIM` und `DIMSIZE` (bis 2026.54 ging
  dort `2.0`).
* Pixel schneiden Nachkommastellen ab, jetzt auch in der gui (bis 2026.54
  war `GUI_BUTTON(w, "ok", 50.5, …)` ein Fehler) und im chart (`CHART_NEW`
  rundete, jetzt abgeschnitten wie in der Grafik).
* `PARTICLE_EMIT` nimmt eine Anzahl als glatte Kommazahl, statt zu runden.

**Texte**

* `REPEAT$` und `SPACE$` klemmen eine negative Anzahl auf 0 wie `LEFT$`,
  `RIGHT$`, `MID$` und `PADL$`. 2026.54 hatte sie zum Fehler gemacht, das
  ist zurückgenommen: jeder Textbefehl klemmt.
* `"aus"`, `"nein"`, `"off"` heißen überall FALSE (bis 2026.54 schaltete
  `GUI_LABEL_SET(…, "selectable", "aus")` die Auswahl ein); INPUT in eine
  BOOLEAN-Variable liest dieselbe Liste.
* Die typisierten `_OR`-Getter (`JSON_GET_INT_OR` & Co.) melden eine
  Vorgabe falschen Typs, statt sie zurückzugeben.

**Zeilenenden.** Eine Zeile endet an LF und verliert genau ein CR davor, in
`READLINE`, `READLINES`, `SERIAL_READLINE` und `INPUT` gleich. Bis 2026.54
schnitt `READLINE` jedes CR am Ende ab (eine Zeile `a` + CR + CR + LF heißt
jetzt `a` + CR), und `SERIAL_READLINE` lieferte die Zeile mit CR und LF.
`SPLIT$` bleibt wörtlich; für Text in Zeilen gibt es `TEXT_LINES`.

**Handles**

* Ein Besitzer nimmt seine Kinder mit wie gui und ATLAS: `DB_CLOSE`
  schließt die offenen Ergebnisse seiner Verbindung (bis 2026.54 ließen sie
  sich weiter lesen), `SAMPLE_FREE` lässt die Klänge von `SAMPLE_PLAY`
  verstummen, `AUDIO_LISTENER_FREE` nimmt seine Emitter mit. Ein Kind nennt
  danach den Besitzer im Grabstein.
* `ATLAS_FREE` gibt ein Bild, das das Programm selbst geladen hat, nicht mehr
  mit frei; ein Modell zeichnet nach `IMAGE_FREE` seiner Textur die
  Standardtextur; `LIGHT_POINT` über der Grenze ist ein Fehler statt -1;
  `WS_CLOSE` gibt den Platz frei.
* Grabstein-Meldungen nennen den neuen Freigeber (`… wurde mit IMAGE_FREE
  freigegeben`). Ja/Nein-Abfragen (`DB_PING`, `…_IS_OPEN`, `…_RUNNING` …)
  liefern nach dem Schließen FALSE.

**gui und Grafik**

* `GUI_TEXTAREA_LINE_COLORS` liest die Farbe wie überall (Deckkraft 0 =
  deckend) und teilt sie mit dem neuen Parameter `opacity` (Vorgabe 0.25).
  Eine Farbe ohne Deckkraft sieht aus wie bisher; **wer die Deckkraft im
  obersten Byte selbst mitgibt, gibt `opacity: 1.0` dazu**, sonst wird sein
  Band ein Viertel so kräftig. `GUI_TEXTAREA_LINE_COLOR_GET(ta, line)` sagt,
  welche Farbe gezeichnet wird.
* `GUI_DOCK_WHERE$` liefert `left`, `right`, `bottom`, `floating`, `window`,
  `closed` (bis 2026.54 deutsch).
* `IMAGE_ROTATE` um 90/180/270 Grad dreht exakt wie `IMAGE_ROTATE_CW` (bis
  2026.54 fehlte ein Streifen); `GESTURE_DRAG_ANGLE` und
  `GESTURE_PINCH_ANGLE` zählen im Uhrzeigersinn wie `PIE` (nach unten = 90,
  bis 2026.54 270).

**Zeit und Prozesse**

* Unter `DHRT_FRAMES` geht `GET_TIME` mit den Bildern (1/60 s je Bild) wie
  `DELTA`; wer unter fester Bildzahl die Wanduhr braucht (Fristen,
  Bildrate), nimmt `TIMER`/`MILLIS`.
* `PROCESS_RUNNING` wird erst FALSE, wenn die Ausgabe des Kindes ganz
  abgelegt ist -- das „fünfmal leer weiterlesen“ ist nicht mehr nötig.
* Die Laufzeit gibt einem Fenster-Kind `DHRT_PARENT_PORT` (bisher
  `DHRT_ELTERN_PORT`, wird weiter gelesen).

**Meldungen.** Typfehler schreiben „erwartet“ klein und nennen, was kam;
jede Indexmeldung hat eine Form (ein leeres Feld „gibt es nicht“ statt
„[0..-1]“, „in Dimension 1“ nur bei mehreren Dimensionen); ein fehlender
Schlüssel in MAP, SAVE, SCENE oder JSON sagt, womit man vorher fragt; die
Meldung nennt den gerufenen Befehl (SQRT statt SQR, die ECS-Befehle statt
„Q:“). Wer in `CATCH` auf einen genauen Text prüft, prüft auf den neuen.

**Kommandozeile**

* Fehlerzeilen der Werkzeuge beginnen mit „dhrt <unterbefehl>:“ und kommen
  unter `DHRT_LANG=en` englisch; `dhrt bild x y abc` ist ein Fehler statt
  still 90 Bilder; `dhrt --version` nennt unter `DHRT_LANG=en` die
  Cargo-Features.
* Die Werkzeuge enden mit 2 bei einem falschen Aufruf und mit 1 bei einem
  Fehler während der Arbeit: `dhrt test` mit einem Pfad, den es nicht gibt,
  und `dhrt fmt` mit einer kaputten Datei enden jetzt mit 1 (bis 2026.54
  mit 2), `dhrt paket -C` ohne Ordner und `dhrt profile` ohne Datei mit 2
  (bis 2026.54 mit 1), `dhrt doku`/`pruef` außerhalb eines Repos mit 1. Ein
  Programm unter `dhrt run` endet weiter mit 2, wenn es nicht übersetzt oder
  abbricht.

[Alle Notizen zu 2026.55](releases/release-2026.55.md)

## 2026.54

**Meldungen.** Viele Fehlertexte haben einen neuen Wortlaut. Wer im `CATCH`
einen Text vergleicht, prüft nach.

* Die Kopfzeile eines Laufzeitfehlers nennt den Ort vorn:
  „`spiel.dh:12: Laufzeitfehler: …`“ (englisch „`Runtime error`“), vorher
  „Laufzeitfehler in spiel.dh:12: …“.
* Jede Meldung nennt den Befehl so, wie er im Programm steht, und ein
  Typfehler die Stelle: „`MID$: erwartet INTEGER (Arg 2), erhalten STRING`“.
  Meldungen, die mit dem Modul begannen (`USB:`, `MIDI:`, `SPRITE:` …,
  „HTTP-Fehler:“, „Scene-Stack ist leer“), nennen den Befehl.
* Die Argumentzahl hat einen Wortlaut („`CSV_LOAD: erwartet 1 bis 3
  Argumente, erhalten 4`“), auch bei eigenen Funktionen, die wie ein Builtin
  mit ihrem geschriebenen Namen melden.
* Ein Index außerhalb heißt überall „`Index 5 ausserhalb [0..1]`“, ein Port
  „`Port 0 liegt ausserhalb 1..65535`“, eine fehlende Datei „`NAME: Datei 'x'
  nicht gefunden (gesucht relativ zu …)`“, ein ungültiges Handle „`NAME:
  ungueltiges PDF-Handle 7`“ bzw. „`… wurde mit PDF_CLOSE geschlossen`“,
  ein fehlendes Modul „`NAME: gibt es in dieser Laufzeit nicht (ohne
  datenbank gebaut)`“.
* Jede Meldung kommt mit `DHRT_LANG=en` englisch an (bis 2026.53 rund 90
  deutsch), ebenso `dhrt test`, `fmt`, `paket`, `aufnehmen`, `doku` und die
  Hilfe; „Verwendung:“ heißt „Aufruf:“. Ein `THROW`-Text gehört dem Programm
  und wird nicht mehr übersetzt.
* Eine Panik in einem Befehl ist ein Laufzeitfehler, den `TRY` fängt („…
  interner Fehler der Laufzeit … -- bitte als Fehler in dhrt melden“), statt
  das Programm zu beenden.

**Übersetzen**

* **Eine falsche Zahl von Argumenten an einen eingebauten Befehl ist ein
  Fehler beim Übersetzen** (bis 2026.53 eine Warnung); `--check` und der
  Editor zeigen alle solchen Stellen. Ein Komma in einer Vorgabe
  (`separator$ = ","`) zählt nicht mehr als Parameter.
* Ein Modultyp, der ein echter Wert ist (`VEC2`, `JSON_HANDLE`, `SPRITE` …),
  nimmt nur seinesgleichen oder NIL: `DIM j AS JSON_HANDLE = 5` ist ein
  Fehler.
* `IMAGE`, `SOUND` und `FILE` sind keine Schlüsselwörter mehr: ein Parameter
  `file` oder eine Variable `sound` geht; als Typ gelten sie weiter.
* Zweitnamen für Parameter gelten nur bei ihrem Befehl: `RGB(result: 255)`
  oder `HSV(handle: 120)` sind Fehler (bis 2026.53 setzten sie still `r`
  bzw. `h`). Die kurzen alten Namen (`h:` für `handle`, `p:` für `path` …)
  gelten weiter.

**Handles tragen ihre Art.** `TYPEOF(p)` sagt `PDF` statt `INTEGER`,
`p IS PDF` ist TRUE. Ein Handle der falschen Art ist ein Fehler
(„`XLSX_SHEET_COUNT: Argument 1 erwartet ein XLSX-Handle, erhalten ein
PDF-Handle`“) -- bis 2026.53 traf `MODEL_FREE(bild)` still das Modell 0,
`SOUND_PLAY(bild)` den Klang 0, `NET_CLOSE(listener)` den Socket gleicher
Nummer.

* Neue Arten, auch für Modelle, Schriften, Shader, Render-Ziele, Licht,
  Menüs, Prozesse, Kindfenster, Timer und Aufträge. Eine INTEGER-Variable
  nimmt weiter die Nummer; Rechnen mit einem Handle ist ein Fehler,
  Vergleichen geht.
* Eine Nummer, die es nie gab, an einen Freigeber ist ein Fehler (bis
  2026.53 schwiegen 28 davon, etwa `DB_CLOSE`, `NET_CLOSE`, `PDF_CLOSE`);
  doppelt freigeben bleibt still. Ein freigegebenes gui-Widget lässt sich
  fragen, aber nicht mehr setzen.
* `…_IS_CONNECTED`/`…_IS_OPEN` liefern nach dem Schließen FALSE, eine
  Nummer, die es nie gab, ist ein Fehler.
* `RENDERTARGET_*` nehmen nur Ziele aus `RENDERTARGET_NEW`, nicht die
  internen der gui.
* `LOADSOUND`/`SOUND_LOAD` haben einen Cache wie `LOADIMAGE`; `LOAD_ASSETS`
  lädt auch die Sektion `sounds`.
* `SHADER_LOAD` eines Shaders, der sich nicht übersetzen lässt, und
  `LOADMODEL` einer fehlenden Datei sind Fehler (vorher -1 bzw. Handle 0);
  `SHADER_SET*`/`POSTFX` mit einem Shader, den es nicht gibt, ebenso.
* `HTTP_READY`/`HTTP_RESULT`, `TASK_*`, `SHELL_*`, `DB_QUERY_*` mit einer
  Nummer, die es nicht (mehr) gibt, sind Fehler.

**Zeit nach einer Regel.** Fristen in ms, Bild-Schritte in Sekunden wie
`DELTA()`.

* Ein Parameter in ms nimmt eine Zahl >= 0, auch mit Komma
  (`TWEEN_NEW(0, 1, 16.6)`, `TIMER_AFTER(0.5, …)`); negativ ist überall
  derselbe Fehler. `SPRITE_UPDATE`, `PARTICLE_UPDATE`, `ANIM_FSM_UPDATE`
  rechnen mit der ms-Zahl, wie sie ist (vorher auf ganze ms gerundet: bei
  300 Bildern je Sekunde lief die Animation 10 % zu langsam). In Sekunden
  gibt es dafür `SPRITE_STEP`, `PARTICLE_STEP`, `ANIM_FSM_STEP`.
* Ein Bild-Schritt in Sekunden ab 1 ist ein Fehler („dt 16 ist in Sekunden
  gemeint“), außer es ist genau das letzte `DELTA()`. `CHART_UPDATE(c, 16)`
  lief bis 2026.53 still 16 Sekunden in einem Bild.
* Fristen: `-1` heißt ohne Frist, `0` beim Lesen eines Stroms „nicht
  warten“, bei einer Anfrage ist 0 ein Fehler. Der Aufbau jeder Verbindung
  wartet höchstens `NET_SET_CONNECT_TIMEOUT` (Vorgabe 5000 ms).
* `SLEEP`, `CAMERA_SHAKE`, `GUI_ANIMATE`, die Audio-Fades rechnen mit
  Kommazahlen statt abzuschneiden. `TWEEN`, `CAMERA_SHAKE` und `timer`
  laufen auf einer Spieluhr. Die gui-Metrik `caret_period` heißt
  `caret_period_ms`.

**Einheiten und Bereiche**

* **Deckkraft ist überall 0..1**: `IMAGE_FILL_RECT` & Co., `IMAGE_FRAME`,
  `IMAGE_GRADIENT`, `GUI_TEXTAREA_BACKGROUND` (bis 2026.53 0..255 --
  `IMAGE_FILL_RECT(…, 0.5)` stanzte still ein Loch). `WINDOW_OPACITY` und
  die Deckkraft in Diagramm und Stildatei melden einen Wert außerhalb statt
  zu klemmen; `COLOR_LERP` mischt die Deckkraft mit.
* **Lautstärke ist 0..1**: über 1 ist ein Fehler (nur `AUDIO_SOUND_MIX`
  verstärkt bis 4), `GUI_SOUND` zählt 0..1 statt Prozent. Erzeugte Klänge
  (`AUDIO_TONE`, `AUDIO_NOTE` …) spielen ihre Lautstärke einmal (bis 2026.53
  zählte sie doppelt: 0.5 klang wie 0.25).
* Werte außerhalb des Bereichs melden sich, statt still geklemmt zu werden
  (`HSV`, `FBM`, `NUMFMT$`, `REPEAT$`, `CHAR_SET_*`, gui-Einstellungen …);
  `FORMAT$("%d", 2.7)` ist ein Fehler wie bei `%x`, `IMAGE_ROTATE` dreht um
  ganze Grad. `FLOOR`/`CEIL`/`ROUND` melden einen Überlauf wie `INT`.
* Kaputte Daten melden sich: `URL_DECODE("50%zz")`, eine offene Anführung in
  `CSV_PARSE`/`CSV_LOAD` (mit Zeile).
* Ein Schalter nimmt BOOLEAN oder Zahl, ein Text ist ein Fehler (vorher war
  „nein“ wahr). Werte in Feldern und MAPs prüft dieselbe Regel wie
  Variablen.
* Umgebungs-Schalter: aus bei `0`, `false`, `no`, `off`, `nein`, `aus` oder
  leer -- `DHRT_NO_AUDIO=0` ist jetzt aus. Alle heißen `DHRT_…` englisch
  (`DHRT_PATH` statt `DH_PATH` …); die alten Namen gelten weiter. Relative
  Pfade in `DHRT_SCREENSHOT`, `DHRT_CONTACT` & Co. gelten vom Startort.

**Optionswörter.** Eingaben gelten deutsch und englisch, ohne Groß/klein;
Abfragen liefern das **englische** Wort: `GUI_GET_ALIGN$` „center“ statt
„mitte“, ebenso Knopfart, Form, Bildmodus, Zeigerform, Schriftstil,
`GUI_SOUND_LOG$`, `DRAG_OUT_*`. Wer mit dem deutschen Wort vergleicht,
stellt um. Ein unbekanntes Wort meldet die Liste (`GUI_SET_ANCHOR(k,
"oben")` fiel still auf unten). `GUI_DIALOG`/`GUI_PROMPT`, `KEY_NAME$` und
die Wochentage in `ZEIT_FORMAT$` folgen der Sprache der Laufzeit.

**Oberfläche**

* `GUI_<W>_SET` nimmt den Schlüssel deutsch oder englisch in jeder
  Schreibweise, jede Art hat ihr `GUI_<W>_GET` (ganze Zahlen als INTEGER:
  `PRINT` zeigt `24` statt `24.0`).
* `GUI_LISTBOX_ITEM_RECT`, `GUI_TREE_ITEM_RECT`, `GUI_TABLE_ROW_RECT`,
  `GUI_TABCONTROL_ITEM_RECT`, `GUI_CANVAS_X/Y/W/H` und die Richtext-Lagen
  liefern logische Punkte wie `GUI_GET_X` (bis 2026.53 Bildschirmpixel, bei
  `GUI_SCALE(2)` das Doppelte); Pixel liefern die neuen `…_SCREEN_…`-Namen.
  Das Handbuch sagt je Befehl, ob er ab dem Fenster oder ab dem Schirm
  zählt.
* Die `.dhform` schreibt jede Einstellung, die von der Vorgabe abweicht, und
  liest sie zurück (bis 2026.53 gingen etwa 9 von 11 des Textbereichs
  verloren); Bild- und Font-Handles stehen nicht mehr darin.
* `GUI_CHANGED` meldet auch Haken, Mehrfachauswahl, das Umklappen im
  Akkordeon und gewählte Tabellenzeilen; `GUI_GET_TEXT$` liefert bei
  `GUI_RICHTEXT` den Text.
* `GUI_LISTBOX/DROPDOWN/TABLE/TREE_SET_SELECTED` nehmen -1 für keins und
  melden einen Index außerhalb (vorher still -1).
* Rollbalken sind überall 8 Punkte breit; Übergänge mischen die Deckkraft;
  mit „weniger Bewegung“ stehen Fortschrittsband, Kreisel und Fensterglanz
  still. Ein Popover in einem nativen Fenster steht in diesem Fenster und
  nimmt Klicks.

**Dateien und Geräte**

* `MIDI_FILE_LOAD`, `GUI_LOAD`, `VIDEO_LOAD`, `DB_OPEN` und weitere finden
  eine Datei wie `FILE_EXISTS`, auch im exportierten Bündel (bis 2026.53
  brachen sie dort ab); `TILED_LOAD` & Co. lesen wie `JSON_LOAD` (ein BOM
  stört nicht).
* `SAVESCREENSHOT` meldet einen fehlenden Ordner oder eine Endung, die es
  nicht schreiben kann. `CLIPBOARD_SET_IMAGE` liefert nichts mehr; ein
  Misserfolg ist ein Fehler.
* USB und Bluetooth nehmen Text als UTF-8 (vorher latin-1); einzelne Bytes
  gehen mit `…_WRITE_BYTES`. Senden über eine abgerissene Leitung liefert 0
  Bytes wie `NET_SEND`. `WIFI_CONNECT` liefert FALSE, wenn das System
  ablehnt.
* dhrt meldet sich bei Servern als `Drachenhauch/<Fassung>
  (+https://github.com/HasoSchno70/Drachenhauch)`.

**Eingabe und Grafik**

* `WAITKEY` liefert Sondertasten als DH-Code (`WAITKEY() = KEY_LEFT` ist
  wahr). `JOY_BUTTON_*` gelten auch in `KEYHIT` & Co.
* `SCROLL(dx, dy)` ist ein Fehler, der sagt, was stattdessen verschiebt.
* `SPRITE_COLLIDES` rechnet mit `SPRITE_SET_SCALE` wie das Zeichnen.

**Kommandozeile**

* `dhrt run` ohne Datei endet mit Code 2 und der passenden Zeile der Hilfe.
  `dhrt --runsrc` gibt es nicht mehr. `daten/builtin_index.json` hat kein
  `kind` und kein `count` mehr.

[Alle Notizen zu 2026.54](releases/release-2026.54.md)

## 2026.53

**Übersetzen**

* **Eine Zuweisung an eine `CONST` ist ein Fehler beim Übersetzen**, auch in
  Code, der nie läuft (vorher erst zur Laufzeit, `--check` schwieg).
  Verdeckt ein Parameter, eine lokale Variable oder ein Feld die Konstante,
  bleibt die Zuweisung erlaubt.
* **Ein ENUM-Wert, den es nicht gibt** (`Stoff.SNAD`), ist ein Fehler beim
  Übersetzen, mit Vorschlag.
* **Eine `COROUTINE`-Variable nimmt nur noch Koroutinen.**
* **Neue Warnungen:** `a BAND b + c` ohne Klammern (gelesen wird
  `a BAND (b + c)`; ebenso `BOR`, `BXOR`, `SHL`, `SHR`), eine Koroutine als
  bloße Anweisung (sie liefe nie), `TRY … END TRY` ohne `CATCH` und
  `FINALLY` (es verschluckt den Fehler, wie bisher).

**Grafik**

* **raylib 6.2** zeichnet an einigen Stellen anders, wo 6.0 falsch lag:
  `NGONOUTLINE` mit Dicke ist so dick wie im Handbuch (vorher etwa ein
  Viertel), Kreise in Bildern sind rechts eine Spalte breiter, die Pose
  einer GLTF-Animation ist minimal anders, und der Bildtakt wartet je Bild
  rund 0,8 ms aktiv. Gamepads bekommen raylibs eigene Zuordnungen.
* **`SHADER_LOAD` mit einer fehlenden Datei ist ein Fehler** (mit
  Vorschlag), statt -1 zu liefern. Ein unbekanntes Uniform in `SHADER_SET…`
  warnt einmal.
* **`BLEND_MODE("subtract")`** zieht die Farbe vom Hintergrund ab und lässt
  die Deckkraft stehen (vorher umgekehrt, samt Deckkraft).
* **`RENDERTARGET_BEGIN` ohne `RENDERTARGET_END` vor `FLIP`** hält mit
  Meldung an, statt schwarz weiterzulaufen.
* **Punktlichter** sind auf Entfernung heller (derselbe Abfall wie beim
  Instancing): in 4 Einheiten etwa halb so hell, in 10 ein Fünftel.
  `MODEL_INSTANCED` verschwindet im Nebel wie `MODEL`.
* **`MESH_TORUS` und `MESH_KNOT` sind so groß wie angegeben** -- Ringe und
  Knoten erscheinen größer als bisher.
* **`LOADIMAGE` lädt eine neu geschriebene Datei neu** (neues Handle, das
  alte bleibt gültig), statt das alte Bild aus dem Zwischenspeicher zu
  liefern.

**Ton**

* **MOD- und XM-Musik ist gut 5 dB leiser**: Der Spieler rechnet jetzt die
  Lautstärke ein, die das Modul selbst vorgibt, und übersteuert nicht mehr.
* **`AUDIO_MOD_REMOVE`** stellt den festen Wert des Parameters wieder her,
  statt den letzten Wert des Modulators stehen zu lassen.
* **`AUDIO_FFT` und `MIC_FFT` klingen nach der Uhr ab.** Wer öfter als
  sechzigmal je Sekunde fragt, sieht die Bänder langsamer fallen.

**Physik**

* **Ein entfernter `physics2d`-Körper meldet sich** bei jeder Abfrage,
  statt still (0, 0) zu liefern; `PHYS2D_BODY_EXISTS` fragt vorher.

**Oberfläche**

* **`GUI_VALIDATE_LIVE`** prüft beim Verlassen eines Felds nur, was sich
  seit dem Fokus geändert hat; ein leeres Pflichtfeld meldet
  `GUI_VALIDATE`.
* **Ein leeres Zahlenfeld** bindet `NULL` statt eines leeren Texts.
* **Zeilenfarbe und Zebrastreifen einer Tabelle** reichen bis zum Rand.
* **`GUI_DIALOG`** ist höchstens 640 breit und bricht lange Zeilen um.
* **Die leise Schrift (`muted_fg`) und die gewählte Tabellenzeile** haben in
  jedem Thema mindestens 4,5:1 Kontrast; einige Farben sind dafür kräftiger.

[Alle Notizen zu 2026.53](releases/release-2026.53.md)

## 2026.52

* **Meldungen in der Sprache des Systems.** Ohne `DHRT_LANG` schreibt dhrt
  seine Meldungen auf einem deutschen System deutsch, auf jedem anderen
  englisch (vorher immer deutsch). Was ein Programm in einer
  `CATCH`-Variable sieht, bleibt deutsch. Wer Ausgaben vergleicht, setzt
  `DHRT_LANG=de`.
* **IDE und Studio folgen ohne Einstellung ebenfalls dem System.** Auf einem
  englischen Windows starten sie englisch; in der IDE stellt Ansicht →
  „Sprache: Deutsch“ beim nächsten Start um, das Studio folgt der Einstellung
  der IDE.
* **`dhrt --export` nimmt von selbst die kleinste passende Laufzeit**
  (vorher nur mit `--schlank`, das weiter geht). `--voll` nimmt die ganze --
  etwa für ein Programm, das mit `IMPORT … OPTIONAL` und `MODULE_AVAILABLE`
  zur Laufzeit nachsieht, was der Bau kann.
* **Eine `.dhc` aus einer anderen Fassung wird abgewiesen** („Diese .dhc
  stammt aus dhrt …“), statt still anders zu laufen. Eine ohne Fassung
  (vor 2026.52 übersetzt) läuft wie bisher.
* **`DIRLIST(pfad, "")`** liefert alle Einträge (vorher keinen).
* **Die Signaturen nennen englische Parameternamen** (`color` statt
  `farbe`) -- im Hover, in der Vervollständigung und in den Handbüchern.
  Parameter mit Vorgabe stehen nicht mehr im Gerüst der Vervollständigung.

[Alle Notizen zu 2026.52](releases/release-2026.52.md)

## 2026.51

* **Neue Warnung: anders geschrieben als angelegt.** Wer `CONST CW` anlegt
  und später `cw` schreibt, bekommt beim Übersetzen eine Warnung (bei
  `dhrt run` auf stderr, im Editor die gelbe Linie). Das Programm läuft
  unverändert -- Groß/klein zählt weiter nicht. Strg+. oder
  `dhrt fmt --schreibweise` schreibt die Namen so wie angelegt.
* **Ein Label misst seine Breite am Text**, bis `GUI_SET_BOUNDS` oder
  `GUI_SET_WRAP` eine setzt; `GUI_GET_W` liefert die echte Breite.
* **Die Schrift eines Knopfs mit Farbverlauf** richtet sich nach der
  ungünstigsten Stelle des Verlaufs, `GUI_A11Y_CHECK$` misst dort.
* **Listen im gespiegelten Fenster** (`GUI_WINDOW_RTL`) spiegeln jetzt auch
  ihr Inneres.
* **Circuit Runner:** die Roboter ziehen halb so oft wie bisher (Taste T im
  Menü schaltet aufs Original); aufgezeichnete Lösungen passen nur noch im
  Originaltempo.

[Alle Notizen zu 2026.51](releases/release-2026.51.md)

## 2026.50

* **Farbige Knöpfe haben die lesbarere Schrift.** Auf einem Knopf mit
  eigener Grundfarbe (Primär, Erfolg, Warnung) wählt die gui die Schrift
  jetzt nach dem höheren Kontrast: auf dem Cyan des dunklen Themas, auf
  Grün und Orange steht dunkle Schrift statt weißer (vorher 2,1:1 bis
  3,4:1). Der Akzent von `modern_light` ist etwas dunkler (`#1D6DCE`).
* **Emoji kommen in Farbe.** Die Textfarbe gilt für sie nicht mehr, nur
  ihre Deckkraft.
* **Gespiegelte Fenster (`GUI_WINDOW_RTL`)** spiegeln jetzt auch Textbereiche,
  Tabellen und Bäume innen, und deren Rollbalken stehen links.
* **`WINDOW_WAIT_EVENTS`** wartet je Bild genau so lange, wie nichts
  ansteht: nach einer Eingabe läuft es 0,35 s ohne Warten nach, mit fester
  Bildzahl (`DHRT_FRAMES`) wartet es nie.
* **Schreibmarke und Hilfetext** rechnen in Sekunden statt in Bildern --
  bei 60 Bildern je Sekunde wie bisher.

[Alle Notizen zu 2026.50](releases/release-2026.50.md)

## 2026.49

* **Strg+Umschalt+P öffnet in jedem Programm mit Menü- oder Werkzeugleiste
  die Befehlspalette.** Hat das Programm selbst ein Menükürzel auf dieser
  Taste, geht seines vor; `GUI_PALETTE_KEY(FALSE)` schaltet die Taste ab.
  Solange die Palette offen ist, bekommt kein Textfeld darunter die Tasten.
* **Aus der IDE gestartete Programme** öffnen mit **Strg+Umschalt+I** den
  Inspektor (die IDE setzt `DHRT_INSPEKTOR=1`). Ein Programm, das selbst
  gestartet wird, bemerkt davon nichts.
* **Ein Klick in ein rechtsbündiges Textfeld** (`GUI_SET_ALIGN`) setzt die
  Schreibmarke jetzt an die Klickstelle; vorher landete sie am Ende. Der
  Platzhalter eines solchen Feldes läuft nicht mehr über den Rand.
* **Die Vervollständigung der IDE** schlägt hinter `AS` und `OF` nur noch
  Typen vor -- `DIM w AS GUI_WIN` nahm vorher den ersten passenden Befehl.

[Alle Notizen zu 2026.49](releases/release-2026.49.md)

## 2026.48

* **Während eines modalen Dialogs gelten seine eigenen Menüs.** Bisher war
  während eines modalen Dialogs jedes Menü gesperrt -- auch das Kontextmenü
  und die Menüleiste im Dialog selbst. Jetzt gehen die des Dialogs, die der
  Fenster dahinter bleiben gesperrt.
* **`GUI_DOCK_WHERE$` kennt einen neuen Ort:** `fenster` für eine
  abgerissene Leiste. Ein Programm, das die Antwort mit `SELECT CASE`
  auswertet, sieht diesen Wert nur, wenn eine Leiste abgerissen wird.
* **Aufnahmen (`AUTOMATION_RECORD`)** schreiben für echte Fenster zusätzliche
  Zeilen `n ...` ans Ende der Datei. raylibs Leser übergeht sie; alte
  Aufnahmen spielen unverändert.

[Alle Notizen zu 2026.48](releases/release-2026.48.md)

## 2026.47

* **Ein Klick geht an das oberste Widget.** Liegen zwei Widgets übereinander,
  bekam bisher das zuerst angelegte den Klick, gezeichnet wurde aber das
  zuletzt angelegte oben -- so ließ sich der OK-Knopf im Fenster „Über
  Drachenhauch“ nur mit Enter drücken. Jetzt fragen Klick, Zeichnen und
  `GUI_HIT_TEST` dieselbe Reihenfolge. Wer sich (unbeabsichtigt) darauf
  verlassen hat, dass ein darunterliegendes Widget den Klick bekommt, legt es
  zuletzt an.
* **Eine Beschriftung zeichnet ihren eigenen Grund und Rand:**
  `GUI_SET_COLOR(lbl, "bg", ..)` und `"border"` sowie `bg`/`border` aus der
  Stildatei galten für `GUI_LABEL` bisher nicht. Eine Stildatei, die Labels
  einen Grund gibt, zeigt ihn jetzt.
* **Der Rand eines großen Textbereichs im Fokus ist leiser:** über der
  Metrik `verlauf_hoehe` mischt sich der Akzent mit der Randfarbe. Ein am
  Widget gesetzter Akzent gilt unverändert.

[Alle Notizen zu 2026.47](releases/release-2026.47.md)

## 2026.46

* **Glutfaden, Funkenflug und die Kühlschrank-App liegen nicht mehr in diesem
  Repo und nicht mehr im Installer.** Sie haben eigene Repos:
  [Glutfaden](https://github.com/HasoSchno70/Glutfaden) (Kreuzstich-Editor),
  [Funkenflug](https://github.com/HasoSchno70/Funkenflug) (Schaltplan-Editor) und
  [Kuehlschrank-Drachenhauch](https://github.com/HasoSchno70/Kuehlschrank-Drachenhauch)
  (Studio-Projekt), jeweils mit ihrer ganzen Geschichte und unter derselben
  Lizenz. Sie laufen mit dieser Fassung wie bisher.
* **Der Form-Designer (`examples/197_form_designer.dh`) ist entfernt**; das
  Drachenhauch Studio ersetzt ihn. Eine `.dhform` im Projektbaum der IDE geht
  jetzt im Studio auf, der Installer löscht die alte Verknüpfung.
* **Spiele und Bücher liegen in eigenen Ordnern:** `spiele/` (Pyramid Pusher,
  Circuit Runner, Voidreaver, Restaurant, Kaminfeuer) und `buecher/`
  (`referenz`, `einstieg`, `galaga`, `tippspiel` statt `buch-*`). Wer sie aus
  dem Quelltext startet, nimmt den neuen Pfad, etwa
  `dhrt run spiele/pyramid_pusher/pyramid_pusher.dh`. Die Vokabellisten des
  Einstiegsbuchs bleiben unter `buch-einstieg/vokabellisten/`, damit die
  Adresse in schon verteilten Büchern gültig bleibt.
* **Physik (`PHYS2D_*`, `PHYS3D_*`) rechnet mit Rapier 0.36 statt 0.22.**
  Bahnen können in den letzten Stellen anders ausfallen. Ein schlafend
  angelegter Stapel bleibt weiter ruhig bis zum ersten Anstoß, setzt sich aber
  im allerersten Schritt um gut einen Millimeter, wo er vorher genau
  stehen blieb.

[Alle Notizen zu 2026.46](releases/release-2026.46.md)

## 2026.45

* **Enter auf einem Kästchen, Schalter, Optionsfeld oder Zahlenfeld drückt den
  Standard-Knopf** (wie unter Windows, macOS, Qt und im Web). Vorher schaltete
  Enter das Kästchen um, und ein Dialog ließ sich nicht mit Enter bestätigen;
  umgeschaltet wird mit der Leertaste.
* **In einer nicht bearbeitbaren Klappliste wählt `GUI_SET_TEXT` den Eintrag**
  mit diesem Text, und `GUI_TEXT` liefert die Auswahl. Vorher setzte es einen
  Text, den die Liste nicht zeigte.
* **`HTTP_STATUS` ist 0, wenn eine Anfrage ohne Antwort scheiterte** (kein
  Netz, Zeitüberschreitung) -- vorher stand dort der Status der Anfrage davor.
* **Ein Klick in das Monatsgitter (`GUI_DATEPICKER`) trifft den Tag auch mit
  `wochenbeginn` ungleich Montag.** Vorher zählte der Klick ab Montag, mit
  „Woche ab Sonntag“ traf er den Tag daneben.
* **`AUDIO_SFX`: der Tiefpass schaukelt sich nicht mehr auf.** Bei Resonanz
  und hoher Grenzfrequenz kippte er auf NaN, und der ganze Ton blieb danach
  stumm (gefunden mit Lichterglanz im Browser). Darunter klingt alles wie
  bisher.
* **Im Studio erreicht eine Taste mit Strg oder Alt und jede F-Taste das
  Ereignis `Taste` auch aus einem Eingabefeld**, außer das Feld braucht sie
  selbst (kopieren, einfügen, Pfeile …) oder es ist AltGr. Ein Fenster ohne
  Menüleiste hat so Kürzel.
* **Das Studio baut beim Abgleich einer Datenbank Tabellen ohne
  Fremdschlüssel-Aktionen um.** Vorher nahm `DROP TABLE` beim Umbau über
  `ON DELETE CASCADE` alle Zeilen mit, die auf die Tabelle zeigten -- bei einer
  übernommenen Datei mit Fremdschlüsseln ein stiller Datenverlust.

[Alle Notizen zu 2026.45](releases/release-2026.45.md)

## 2026.44

* **Farbverläufe sehen anders aus – ohne Stufen.** Abgerundete Flächen der gui
  und `GRADIENTV`/`GRADIENTH` (auch in den Farbwählern) runden jede Zeile gegen
  eine eigene Schwelle, statt alle drei Kanäle im selben Moment auf die nächste
  Stufe zu springen. Die sichtbaren Bänder (bis zu 32 Zeilen breit) sind weg,
  die Enden sind genau die angegebenen Farben. Wer ein Bild Punkt für Punkt
  vergleicht, sieht dazwischen leicht andere Werte.
* **Auf großen gui-Flächen ist die Fase leiser** (mit `verlauf_hoehe`): eine
  helle Kante über einer Leiste von 200 Punkten wirkte wie ein Rahmen aus
  Windows 95. Ohne die Metrik bleibt alles, wie es war.
* **`--check` warnt bei Parametern und Klassenfeldern, die eine Konstante
  verdecken** – aber nur, wenn der Name im Block auch anders geschrieben
  vorkommt (`n` neben `N`). Bisher gab es die Warnung nur für lokale
  Variablen; `FUNCTION summe(n AS INTEGER) ... RETURN n + N` rechnete still
  `n + n`. Wer die Warnung sieht, hat sehr wahrscheinlich genau diesen Fehler.

[Alle Notizen zu 2026.44](releases/release-2026.44.md)

## 2026.43

* **Unter Linux funktionieren Render-Ziele jetzt** – `RENDERTARGET_*`,
  `POSTFX` und die HDR-Umgebung (`LIGHT_ENV_HDR`) blieben dort bisher schwarz,
  in jedem Linux-Paket. Die Ursache steckte in raylib (mit gcc übersetzt legte
  es leere Texturen als komprimierte an). Wer unter Linux deshalb auf Effekte
  verzichtet hat, bekommt sie jetzt. Windows und macOS sind unberührt.
* **`FONT_TO_IMAGE`** liest die Zeichenbilder statt des Atlas; das Ergebnis
  ist dasselbe, geht jetzt aber auch unter OpenGL ES.
* **`MQTT_UPDATE` liest alles, was angekommen ist**, nicht mehr ein Stück je
  Aufruf. Wer viele Nachrichten bekommt, sieht sie früher.
* **Ein MIDI-Eingang lässt nur noch SysEx weg.** Uhr-Takte, Zeitcode und
  Active Sensing kommen an, gehen aber in die neue MIDI-Uhr statt in die
  Warteschlange – `MIDI_NEXT` sieht also dasselbe wie bisher.

[Alle Notizen zu 2026.43](releases/release-2026.43.md)

## 2026.42

* **Ein Reiterwerk (`GUI_TABCONTROL`) gibt Klicks an die Widgets seiner
  Seiten weiter.** Bisher schluckte es jeden Klick auf ein Kind: Knöpfe auf
  einer Seite meldeten nie `GUI_CLICKED`, Felder bekamen per Klick keinen
  Fokus. Wer sich mit Tastatur oder `GUI_FOCUS` darum herumgeholfen hat,
  bekommt die Klicks jetzt zusätzlich.
* **`PDF_PREVIEW` setzt Text in der Schrift des PDFs** – den eingebauten
  DejaVu-Schnitten oder einer mit `PDF_FONT_LOAD` geladenen Schrift – und
  Zeichen für Zeichen an die Stelle, die auch das PDF rechnet. Vorher stand
  der Text in raylibs Pixelschrift, und ein rechtsbündiger Betrag endete ein
  Stück zu früh. Vorschaubilder sehen deshalb anders aus als bisher, dafür
  wie das Papier.

[Alle Notizen zu 2026.42](releases/release-2026.42.md)

## 2026.41

* **Ein Drehfeld (`GUI_SPINNER`) nimmt Tastatur-Eingaben.** Bisher kannte es
  nur die Pfeiltasten und seine zwei Knöpfe. Mit dem Fokus ist der Wert jetzt
  markiert, und das erste Getippte ersetzt ihn. Wer bisher Buchstaben- oder
  Zifferntasten abfragte, während ein Drehfeld den Fokus hatte, bekommt sie
  dort nicht mehr – sie gehören dem Feld, wie bei einem Textfeld.

[Alle Notizen zu 2026.41](releases/release-2026.41.md)

## 2026.40

* **Ein fehlendes Blockende heißt jetzt so, wie es ist.** Kommt ein
  `END SUB`, während ein `IF` noch offen ist, meldete der Übersetzer
  „Erwartet IF nach END“ – das las sich, als fehle ein `IF`. Jetzt heißt es
  „END IF fehlt -- hier steht END SUB, aber das IF davor ist noch offen“
  (bzw. „Erwartet END IF“), für alle Blöcke von `IF` bis `STRUCT`. Wer eine
  solche Meldung als Text auswertet, passt den Vergleich an; die
  Schnellkorrektur der IDE kennt beide Formen.
* **`dhrt --export` legt keine eingebundenen Quelltexte mehr neben die
  Exe.** Eine per `IMPORT "datei.dh"` eingebundene Datei galt bisher als
  „verwendete Datei“ und wurde mitkopiert – der Quelltext lag dann offen im
  Bau. Er steckt ohnehin im Bytecode; Bilder, Klänge und andere Dateien
  kommen weiter mit.

[Alle Notizen zu 2026.40](releases/release-2026.40.md)

## 2026.39

* **Die gui zeichnet in der eingebauten Sans statt in der Pixelschrift.**
  Ohne `GUI_FONT` und ohne `SETFONT` nehmen Fenster, Knöpfe, Listen, das
  Modul `ui` und die Diagramme DejaVu Sans in der Textgröße des Programms.
  `TEXT()` und die übrigen Zeichenbefehle bleiben pixelig, Spiele sehen aus
  wie bisher. Wer den alten Anblick will: `GUI_FONT(-1)` schaltet gui, `ui`
  und Diagramme gemeinsam zurück. Die Felder passen unverändert, weil die
  Versalhöhe der Sans kleiner ist als die der Pixelschrift.
* **Meldungen zählen die Dimension eines Feldes ab 1** („Index 5 ausserhalb
  [0..4] in Dimension 1“, vorher „Dimension 0“). Wer eine Meldung mit
  `CATCH` auswertet, prüft die Zahl nach.
* **Text mit Hebräisch oder Arabisch wird von rechts nach links
  gezeichnet**, in den Textbefehlen und jedem Widget (nicht im PDF),
  Arabisch mit seinen verbundenen Formen. Wer eine Zeile schon selbst umgedreht hat, bekommt sie
  jetzt doppelt gedreht und lässt das Umdrehen weg.

[Alle Notizen zu 2026.39](releases/release-2026.39.md)

## 2026.38

* **`\` rundet nach unten wie `FLOOR`**: `-7 \ 2` ist jetzt -4 statt -3.
  `MOD` hat das Vorzeichen des Teilers, und mit dem Abschneiden war
  `(a \ b) * b + a MOD b` bei negativen Zahlen nicht `a`. Für positive Zahlen
  ändert sich nichts. Gilt in der VM, beim Konstantenfalten und im
  Maschinencode.
* **`MODEL_INSTANCED` mit einer Farbe je Instanz** zeichnet in EINEM Aufruf
  statt je Farbe einmal (2600 Würfel: 2380 statt 653 Bilder je Sekunde). Die
  Farbe reist dafür in der untersten Zeile der Matrix mit -- eine
  Projektionsmatrix als Instanz-Matrix geht damit nicht mehr.
* **`DRAWIMAGEPARTEX` mit einem elften Argument ist ein Fehler.** Bisher
  wurde es still übergangen; das zehnte ist jetzt eine Farbe (siehe unten).

[Alle Notizen zu 2026.38](releases/release-2026.38.md)

## 2026.37

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.37](releases/release-2026.37.md)

## 2026.36

* **`GUI_CHANGED` meldet bei einem Baum die Auswahl eines Knotens.** Bisher
  blieb es dort stumm, obwohl die Doku „Auswahl“ nannte; ein Programm, das
  `GUI_CHANGED` auf einem Baum abfragt, bekommt jetzt TRUE, wenn ein Knoten
  angeklickt wurde.
* **Befunde von Plugins** sind jetzt im Code unterstrichen und stehen am
  Zeilenende, wie die Meldungen der Laufzeit. Vorher standen sie nur in der
  Liste der Probleme.
* **`dhrt test` lehnt Text hinter `--- programm` ab** (und hinter den anderen
  Köpfen ohne Inhalt wie `--- verzeichnis` oder `--- zeitgrenze`). Solcher
  Text wurde bisher ohne Meldung übergangen; der Quelltext eines Falls, der
  versehentlich hinter `--- programm` stand, lief also nie. Leerzeilen und
  Kommentare bleiben erlaubt. Keine der 444 Sammlungen im Repository war
  betroffen.

[Alle Notizen zu 2026.36](releases/release-2026.36.md)

## 2026.35

* **Die Zuweisung einer ganzen MAP wird geprüft.** Bisher reichte die
  Laufzeit jede MAP an jedes MAP-Ziel durch: Eine `MAP OF STRING` ging an
  eine `MAP OF INTEGER`, ein Literal mit einer Katze an eine `MAP OF Hund`.
  Jetzt gelten dieselben Regeln wie für Felder:
  * Gleicher Werttyp oder der einer Unterklasse passt. Die MAP behält ihren
    Werttyp, jeder Schreibzugriff prüft ihn.
  * Bei einer MAP ohne Werttyp wird jeder Wert geprüft
    (`Wert 'mia': Erwartet HUND ...`). Gehört sie sonst niemandem, nimmt sie
    den Werttyp an; so wird eine frische MAP von Ganzzahlen auch eine von
    Kommazahlen.
  * Sonst bricht die Zuweisung ab.

  Ein MAP-Literal hat nur noch einen Werttyp, wenn alle Werte dieselbe Art
  haben. Bisher gab der erste ihn vor, und `{"a": 1, "b": "x"}` galt als
  `MAP OF INTEGER` mit einem Text darin. Im Repository bricht dadurch kein
  Programm ab (geprüft mit `dhrt --check` über alle `.dh`-Dateien und mit
  allen Prüfsammlungen).

[Alle Notizen zu 2026.35](releases/release-2026.35.md)

## 2026.34

* **Der Typ einer Klasse wird geprüft.** Eine Variable, ein Parameter, ein
  Feld, ein Feldelement, ein MAP-Wert oder eine Rückgabe vom Typ `Tier` nimmt
  nur noch `NIL` und Instanzen von `Tier` oder einer Unterklasse. Bisher
  reichte die Laufzeit alles durch: `DIM t AS Tier : t = NEW Auto()` lief, und
  der Fehler kam erst beim nächsten Methodenaufruf, weit weg von der Stelle.
  Jetzt bricht die Zuweisung selbst ab:

  ```
  Laufzeitfehler in spiel.dh:12: Zuweisung an 't': Erwartet TIER (oder eine Unterklasse), erhalten AUTO
  ```

  `dhrt --check` warnt vorher, wo es sicher nie passt. Herunter
  (`DIM h AS Hund : h = einTier`) geht weiter, wenn in `einTier` wirklich ein
  Hund steckt.
* **Felder behalten ihren Elementtyp.** Ein Feld weiß zur Laufzeit, was es
  enthält, und prüft jeden Schreibzugriff selbst. Daraus folgt:
  * Ein Literal mit Objekten wird beim Zuweisen an ein `ARRAY OF X` Element
    für Element geprüft. Bisher ging `h = [NEW Katze()]` an ein
    `ARRAY OF Hund` ungeprüft durch.
  * Ein Feld einer Unterklasse passt an ein Feld der Vorfahrin
    (`ARRAY OF Hund` an `ARRAY OF Tier`). Über den neuen Namen kommt trotzdem
    keine Katze hinein. Bisher hing es daran, wie das Feld entstanden war.

  Im Repository bricht dadurch kein Programm ab (geprüft mit `dhrt --check`
  über alle `.dh`-Dateien und mit allen Prüfsammlungen).

[Alle Notizen zu 2026.34](releases/release-2026.34.md)

## 2026.33

* **Ein zweites `DIM` desselben Namens mit anderem Typ ist ein Fehler.**
  Gross- und Kleinschreibung zählen nicht, `pd` und `pD` sind also dieselbe
  Variable. Bisher gab es dafür nur eine Warnung, und abgebrochen wurde erst
  beim Laufen, an einer ganz anderen Stelle („Feld 'x' existiert nicht in
  b“). Das gilt im Hauptprogramm, in SUB/FUNCTION und in Methoden, ebenso für
  `CATCH e` mit einem späteren `DIM e AS T`. Ein zweites `DIM` mit
  **gleichem** Typ bleibt eine Warnung. Im Repository löst kein Programm den
  Fehler aus (geprüft mit `dhrt --check` über alle `.dh`-Dateien).

[Alle Notizen zu 2026.33](releases/release-2026.33.md)

## 2026.32

* **BYREF bei Methoden schreibt zurück.** `obj.m(a, b)` mit BYREF-Parametern
  lief bisher still wie BYVAL — die Werte kamen nie zurück. Steht die Klasse
  beim Übersetzen fest (auch bei `Self`), kommen sie jetzt zurück. Ist der Typ
  des Objekts nicht bekannt und wird ein BYREF-Parameter übergeben, ist das ein
  Fehler mit dem Hinweis auf `DIM x AS Klasse` (vorher: still BYVAL). Eine
  Überschreibung, die BYREF an anderen Stellen hat, ist ebenfalls ein Fehler.
* **Unter macOS und Linux gilt die Ortszeit.** Bisher war dort die ganze
  Ortszeit UTC: `DATE$`, `TIME$` und `ZEIT_JETZT` gingen in Berlin im Sommer
  zwei Stunden nach, und `ZEIT_PARSE` mit Zone sowie `FILETIME` rechneten
  nicht um. Jetzt kommen Felder und Versatz (samt Sommerzeit am jeweiligen
  Tag) aus der C-Bibliothek, mit den Regeln aus `TZ` bzw. `/etc/localtime`.
  Wer dort Zeiten gespeichert hat, sieht sie um den Zonenversatz verschoben.
  Unter Windows ändert sich nichts.
* **Fehler in Rückrufen fremder Bibliotheken.** Nach einem Fehler laufen
  weitere Rückrufe weiter (bisher lieferte ab dem ersten jeder stumm 0 — in
  einer GTK-Oberfläche reagierte danach kein Knopf mehr). Gemeldet wird der
  Fehler von dem Aufruf, der den Rückruf ausgelöst hat, nicht mehr vom
  nächsten zurückkehrenden irgendwo später.
* **Fehlerorte nennen die echte Datei.** Ein Laufzeitfehler in einer
  importierten Datei sagt `hilfe.dh:3` statt der Zeile in der
  zusammengefügten Quelle unter dem Namen der Hauptdatei; ein Rückruf-Fehler
  sagt `(fall.dh:6)` statt `(Zeile 6)`. `dhrt --check` liefert die Zeile in
  der eigenen Datei und ein neues Feld `file`. Wer Fehlertexte vergleicht oder
  die JSON-Ausgabe auswertet, sieht anderen Text.
* **`TYPEOF` bei Klassen aus einem Namensraum** liefert `KERN.KNOTEN` statt
  des internen `KERN@KNOTEN`; dieselben lesbaren Namen stehen jetzt in
  `--check`, im Sprachserver und in `CODE_CHECK$`.
* **`ZIP_WRITE`** nimmt in `inhalte` Texte und Puffer; alles andere ist ein
  Fehler. Bisher landete ein Puffer still als „<BUFFER n Bytes>“ im Archiv.
* **JSON-Pfade:** `\.` steht für einen Punkt im Schlüssel, `\\` für einen
  Rückstrich (dafür `JSON_KEY$`). Jede andere Folge mit Rückstrich bleibt
  wörtlich — betroffen sind nur Pfade, die `\.` oder `\\` schon enthielten.

[Alle Notizen zu 2026.32](releases/release-2026.32.md)

## 2026.31

* **`GUI_FORM_SAVE` auf eine gelöschte Zeile liefert 0.** Bisher kam die
  id zurück, als wäre gespeichert worden, und die Eingabe war still weg.
  `GUI_FORM_CONFLICT$` sagt dann `geloescht`.
* **`MQTT_UPDATE` wirft nicht mehr, wenn der Broker die Verbindung
  abbricht.** Wie beim net-Modul in 2026.30 ist das ein Zustand:
  `MQTT_IS_CONNECTED` wird FALSE, `MQTT_PUBLISH` und `MQTT_SUBSCRIBE`
  liefern jetzt einen Wahrheitswert. Ein Dashboard ohne `TRY` endete
  bisher beim Neustart des Brokers.
* **Befehle nehmen eine glatte Kommazahl als ganze Zahl** — mit derselben
  Regel wie eine Zuweisung an eine INTEGER-Variable. `/` liefert seit
  2026.16 immer eine Kommazahl, und `GUI_WINDOW("…", BREITE / 2 - 170, …)`
  brach mit „erwartet INTEGER“ ab, obwohl `x = BREITE / 2` ging. `2.5`
  bleibt ein Fehler, die Meldung nennt `INT`, `ROUND` und `\`.

  ```basic
  CONST BREITE = 800
  PRINT LEFT$("abcd", 6 / 3)      ' ab -- 2.0 gilt als 2
  ```
* **`CHART_DATA` mit weniger Punkten kürzt das Diagramm.** Bisher blieb die
  alte Punktzahl stehen, und nach „Woche, dann ein Tag“ hingen Tausende
  Nullen hinter dem Tag.
* **`ZEIT_FORMAT$` versteht die Schreibweise von C und Python**
  (`%Y-%m-%d %H:%M:%S`, `%a`, `%A`, `%%`). Bisher kam so ein Muster wörtlich
  zurück; ein `%`-Platzhalter, den es nicht gibt, ist jetzt ein Fehler.
* **`GENTEX_RADIAL` mit einer `dichte` außerhalb von 0 bis 1 ist ein
  Fehler.** Vorher entstand still eine harte Scheibe statt eines weichen
  Lichts.

[Alle Notizen zu 2026.31](releases/release-2026.31.md)

## 2026.30

* **Bricht die Gegenseite einer Verbindung hart ab, ist das kein
  Laufzeitfehler mehr.** Programm beendet, Absturz, Kabel gezogen:
  `NET_RECV` liefert dann `""`, `NET_RECV_BYTES` einen leeren Puffer,
  `NET_SEND` 0, und `NET_IS_CONNECTED` wird FALSE — so stand es schon in der
  Doku. Bisher warfen `NET_RECV` und `NET_SEND` „Eine vorhandene Verbindung
  wurde vom Remotehost geschlossen“, und unter Windows warf auch
  `NET_UDP_RECV`, sobald ein früheres Paket an einen Port gegangen war, an
  dem niemand mehr lauschte. Ein Spielwirt starb so, sobald sein Gast das
  Fenster schloss. Wer den Fehler mit TRY abgefangen hat, fragt jetzt
  `NET_IS_CONNECTED`; bei UDP sagt nur die Zeit seit dem letzten Paket, ob
  der andere noch da ist.

  ```basic
  IMPORT "net"
  DIM lst AS NET_LISTENER : lst = NET_TCP_LISTEN(0, "127.0.0.1")
  DIM gast AS NET_SOCKET : gast = NET_TCP_CONNECT("127.0.0.1", NET_LISTENER_PORT(lst))
  SLEEP(50)
  DIM s AS NET_SOCKET : s = NET_TCP_ACCEPT(lst)
  NET_CLOSE(gast)
  SLEEP(100)
  DIM t AS STRING : t = NET_RECV(s, 100)
  IF NOT NET_IS_CONNECTED(s) THEN PRINT "Gast ist weg"
  ```

[Alle Notizen zu 2026.30](releases/release-2026.30.md)

## 2026.29

* **`AUDIO_PLAY_AT` stoppt die vorige Instanz desselben Klangs nicht mehr.**
  Ein Sequencer, der dieselbe Hi-Hat mehrere Schritte voraus plant, löschte
  damit bisher die wartende — am Mischer kam von zwei Einsätzen einer an.
  Jetzt legt jedes `AUDIO_PLAY_AT` eine weitere Instanz an; `AUDIO_STOP`,
  `AUDIO_PAUSE`, `AUDIO_RESUME`, `AUDIO_VOLUME`, `AUDIO_PITCH` und die
  Pan-Befehle wirken auf alle. `AUDIO_PLAY` spielt den Klang weiter genau
  einmal.
* **`AUDIO_IS_PLAYING` ist für einen geplanten Klang erst ab seinem Tick
  wahr.** Vorher galt er schon als spielend, während er noch wartete. Neu
  sagt `AUDIO_IS_WAITING`, ob er noch wartet; mit einer entfernten Uhr ist
  beides FALSE.
* **Ein Tastenkürzel ohne Strg oder Alt gehört dem Bedienelement mit Fokus,
  wenn es die Taste selbst benutzt.** Mit `Leertaste` als Kürzel für
  Spielen/Stopp kippte ein Kästchen mit Fokus UND das Kürzel feuerte. Jetzt
  gehen Leertaste und Enter an Knöpfe, Kästchen, Listen und Tabellen,
  Pfeile, Pos1, Ende und Bild an Regler, Listen, Bäume und Reiterwerke,
  Buchstaben an Listen, Bäume, Tabellen und Klapplisten. F1 bis F12 lösen
  weiter immer aus.
* **`FORMAT$` mit einer Maske ohne Platzhalter ist ein Fehler.** Eine
  VB-Maske wie `"#,##0.00"` gab bisher die Maske zurück, der Wert ging still
  verloren. Für deutsche Zahlen gibt es jetzt `ZAHL$` (unten).

[Alle Notizen zu 2026.29](releases/release-2026.29.md)

## 2026.28

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.28](releases/release-2026.28.md)

## 2026.27

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.27](releases/release-2026.27.md)

## 2026.26

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.26](releases/release-2026.26.md)

## 2026.25

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.25](releases/release-2026.25.md)

## 2026.24

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.24](releases/release-2026.24.md)

## 2026.23

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.23](releases/release-2026.23.md)

## 2026.22

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.22](releases/release-2026.22.md)

## 2026.21

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.21](releases/release-2026.21.md)

## 2026.20

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.20](releases/release-2026.20.md)

## 2026.19

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.19](releases/release-2026.19.md)

## 2026.18

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.18](releases/release-2026.18.md)

## 2026.17

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.17](releases/release-2026.17.md)

## 2026.16

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.16](releases/release-2026.16.md)

## 2026.15

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.15](releases/release-2026.15.md)

## 2026.14

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.14](releases/release-2026.14.md)

## 2026.13

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.13](releases/release-2026.13.md)

## 2026.12

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.12](releases/release-2026.12.md)

## 2026.11

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.11](releases/release-2026.11.md)

## 2026.10

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.10](releases/release-2026.10.md)

## 2026.9

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.9](releases/release-2026.9.md)

## 2026.8

Die Notizen dieser Fassung haben dafür keinen eigenen Abschnitt.

[Alle Notizen zu 2026.8](releases/release-2026.8.md)
