# Fenster, Tasten und Testlaeufe

> Entwicklungsgeschichte aus CLAUDE.md (dort bis 2026-11-07), unveraendert
> uebernommen: was wann warum gebaut wurde, welche Fallen es gab, welche
> Tests es pruefen. Klicks zwischen zwei Bildern, Tastennamen, Testfenster ohne Eingabe, Zeitgrenze je Fall.
>
> Dateinamen und Zustaende sind die von damals -- vieles ist seither
> umgezogen (Python ist weg, die Pruefsammlungen liegen in
> `tests/pruef/<thema>/`). Gueltig ist, was im Code steht und was
> CLAUDE.md heute sagt.

## Klicks und Tasten zwischen zwei Bildern (2026-09-30)

raylib liest Maus- und Tastentasten als ZUSTAND (Rueckruf schreibt
`current...State`, einmal je Bild nach `previous` kopiert). Kamen Druecken
UND Loslassen vor dem naechsten Bild an, sah niemand den Klick -- gemessen
mit echten Fensternachrichten: zusammen geschickt 0 von 20, bei 60 Bildern
je Sekunde unter ~16 ms ein grosser Teil, bei 15 Bildern je Sekunde noch
40 ms (Touchpad-Tippen, langsame Programme). `flanken.rs` haengt eigene
GLFW-Rueckrufe (Maus UND Tastatur) vor die von raylib und zaehlt; FLIP holt
die Zaehler nach `automation_tick` ab (`flanken::weiter`). Lag ein ganzer
Druck in der Luecke, gilt die Taste EIN Bild lang als gedrueckt und im
naechsten als losgelassen -- so sehen MOUSEBUTTON/MOUSE_HIT/KEYHIT und die gui
ihn ohne Aenderung. **Regel:** jede Tastenabfrage in graphics.rs geht ueber
`t_unten/t_neu/t_los` bzw. `mouse_button/mouse_hit/mouse_released`, nie direkt
an `self.rl.is_*` (Ausnahme: das Abholen im FLIP selbst). Die Wiedergabe
zaehlt ihre Maus- und Tastenereignisse mit, damit ein Druck im selben Bild
der Aufnahme dasselbe ist wie einer von aussen. Bekannte Grenze: zwei
verschluckte Klicks in DIREKT aufeinanderfolgenden Bildern sieht die gui als
einen (MOUSE_HIT zaehlt beide). Tests `tests/pruef/fenster/klick_im_selben_bild.dhtest`
(9; gegen 2026.18 fallen die 5 neuen, die 4 Gegenproben nicht; echte
Nachrichten ueber `fenstersender.ps1` `klicks:N:MS`/`tasten:N:MS`),
Rust-Tests in flanken.rs.

## Tastennamen ohne Tottasten-Zustand (2026-10-12)

`input_polish` "printable key uses the keyboard layout" fiel seit Fassungen
sporadisch ("Á" statt "A"), auch einzeln. Ursache: GLFW liest die Namen unter
Windows mit `ToUnicode`, und das veraendert den Tottasten-Zustand -- der gilt
NICHT je Prozess. Starten mehrere Programme zugleich, landet der Akzent der
deutschen ´-Taste (in GLFWs Reihenfolge vor A) bei einem anderen: gemessen
8 Fenster zugleich 6 von 48 falsch (`Á`, `Û`, `Ú`, Q als `^`), nacheinander
24 von 24 richtig. Betroffen waren `KEY_NAME$` UND die Belegung fuer
`KEYHIT("z")` und die Menue-Kuerzel (`belegung_auffrischen`). Jetzt
`Graphics::tastenname_roh`: unter Windows `MapVirtualKeyW` (VSC_TO_VK_EX, dann
VK_TO_CHAR; ohne Zustand, eine Tottaste liefert ihr eigenes Zeichen), der
Ziffernblock wie GLFW ueber feste VK_NUMPAD*, erweiterte Scancodes 0x100+x ->
0xE0xx; sonst weiter GLFW (X11 und macOS lesen ohne geteilten Zustand).
**Falle:** `#[link(name = "user32")]` fuer MapVirtualKeyW stellte user32.lib
vor raylib -- LNK2005 CloseWindow/ShowCursor; darum ueber das windows-Crate
(Feature `Win32_UI_Input_KeyboardAndMouse`). Danach 80 von 80 richtig. Test
"key names stay right when several programs start at once" in
`input_polish.dhtest` (faellt mit 2026.25 in 3 von 3 Laeufen).

## Testfenster ohne echte Eingabe (2026-10-06)

Die "wackelnden" IDE-Faelle waren nicht Last (fuenf Runden unter 16
Rechenprozessen gruen), sondern ECHTE Eingaben: wer waehrend eines Laufs
tippte, schrieb in das Fenster eines Falls ("BSCREEN" statt "SCREEN", ein
neuer Reiter mit nur "e"), eine Maus ueber dem Fenster nahm einem Fall den
Tooltip. `dhrt test` setzt jetzt jedem Kind `DHRT_OHNE_EINGABE=1`
(`stillfenster.rs`): GLFW_FOCUS_ON_SHOW aus, GLFW_MOUSE_PASSTHROUGH an
(nachgeschickte Nachrichten kommen trotzdem an), und unter Windows gibt
FLIP den Vordergrund an das Fenster zurueck, das ihn beim Anlegen hatte
(Maximieren und WINDOW_FOCUS aktivieren sonst). "0" schaltet ab.
`WINDOW_FOCUSED()` liefert dann TRUE -- ein Fall der IDE (Aufrufzaehler) hing
am echten Fokus und waere schon vorher gefallen, haette jemand woanders
hingeklickt. Ein `' --- seriell` als KOMMENTAR galt nie (`werkzeug_ide_karte`
und `_korrektur` liefen so parallel) und ist jetzt ein Fehler. Nebenfund:
die Schnellkorrektur der IDE merkte sich eine NUMMER in `probKorr`, die jede
Pruefung neu baut -- aenderte sich der Text bei offener Auswahl, brach Enter
mit einem JSON-Fehler ab; jetzt gilt ein Angebot nur fuer seinen Text
(`korrAngebote`/`korrText`). Tests `tests/pruef/laufzeit/stillfenster.dhtest`
(fremder Leser: Vordergrund, Treffer in der Mitte, WS_EX_TRANSPARENT; die
Vordergrund-Frage schwankt ohne den Schalter, darum die Gegenprobe am Stil)
und ein Fall in `werkzeug_ide_korrektur.dhtest`.

## Zeitgrenze je Fall in `dhrt test` (2026-10-11)

Ein haengender Fall hielt den ganzen Lauf an, ohne Meldung (zweimal gesehen,
in der Konsolen- und der Musik-Runde). Jetzt laeuft jeder Lauf eines Falls
ueber `main.rs::test_lauf` (Leser-Faeden fuer beide Kanaele, Warte-Faden +
`recv_timeout` gegen eine Frist): die Frist gilt dem GANZEN Fall (`--- vorher`,
Hauptlauf, `--- nochmal`, `--- zwischen`, `--- nachher`), Vorrang
`--- zeitgrenze N` im Fall > im Kopf der Sammlung > `dhrt test --zeitgrenze N`
(0 = aus) > `TEST_ZEITGRENZE` = 300 s; Pruefprogramme (`*_pruefung.dh`) haben
dieselbe Vorgabe. Bei Ablauf beendet `prozessbaum_beenden` den Fall samt
Nachkommen (Windows `taskkill /T /F`, sonst `pkill -KILL -P` + `kill -KILL`
-- bewusst OHNE eigene Prozessgruppe, damit Strg+C auf `dhrt test` die Faelle
weiter trifft), und der Fall ist FEHL mit "Zeitgrenze von N s ueberschritten
(Hauptlauf|--- nachher|...) -- abgebrochen; zuletzt: ..." (die letzten drei
Ausgabezeilen). **Die Nachkommen sind der Punkt:** in der Gegenprobe ohne `/T`
lebte das Kind des Falls weiter und hielt die geerbte Ausgabeleitung des
Laeufers offen -- die Pipeline hing, bis es von Hand beendet war. Gemessen:
ein voller Lauf mit `--zeitgrenze 60` hat keinen Fall darueber, die Vorgabe
laesst das Fuenffache. Tests `tests/pruef/werkzeugkette/dhrt_test_zeitgrenze.dhtest` (5,
seriell; die Kinder-Probe ueber eine Pulsdatei), Rust-Test
`zeitgrenze_im_kopf_und_je_fall`. Nebenbefund: `input_polish` "printable key
uses the keyboard layout" faellt auch EINZELN sporadisch ('Á' statt 'A', etwa
einer von drei Laeufen) -- nicht von der Zeitgrenze, noch offen.

## Papierkorb-Liste unter macOS ohne Sperre (2026-12-09)

Im macOS-Job von PR #696 fielen im Lauf mit `DHRT_JIT=aus` zwei Faelle aus
`tests/pruef/module/dateisystem.dhtest` ("papierkorb hin und zurueck",
"papierkorb unter einem kurzen pfad"): `FILE_TRASH_RESTORE` fand nichts, im
Lauf davor mit Maschinencode und auf `main` waren beide gruen. Ursache: die
Faelle einer Sammlung laufen parallel, und unter macOS schreiben beide in
dieselbe Merkliste `Drachenhauch/papierkorb.txt` im Datenordner (der Finder
gibt den Ursprung nicht her). `vergessen` las die Liste, filterte und schrieb
sie zurueck -- haengte ein anderer Prozess dazwischen an, war dessen Zeile
weg. Dasselbe traefe zwei Programme, die zugleich wegwerfen. Jetzt geht jeder
Zugriff ueber `papierkorb::merkliste` mit einer Sperre auf
`papierkorb.txt.lock` (`File::lock`). Rust-Test
`gleichzeitig_geht_nichts_verloren` (8 Faeden, je 40 Eintraege, unter jedem
System). Gegenprobe: ohne Sperre ueberlebten 34 bis 57 von 320 Eintraegen.
Den macOS-Zweig selbst prueft nur die CI; hier wurde er einmal probeweise
unter Windows mituebersetzt.

## Papierkorb-Faelle seriell (2026-12-09)
Im Windows-Job von PR #697 (Fassung 2026.61) fiel "der papierkorb des
rechners zaehlt das weggeworfene mit" mit `FALSE FALSE`: der Zaehlfall
liest `TRASH_COUNT` vor und nach seinem `FILE_TRASH`, und "papierkorb hin
und zurueck" lief daneben im selben Papierkorb -- holte es zwischen den
beiden Zaehlungen seine Datei und seinen Ordner zurueck, ging das +1 darin
unter. Die Merkliste aus dem Abschnitt davor hilft dagegen nicht; den
Papierkorb des Rechners gibt es nur einmal. Die Papierkorb-Faelle stehen
jetzt in `tests/pruef/module/papierkorb.dhtest` mit `--- seriell`.
Gegenprobe mit erzwungener Ueberschneidung (Pausen im Zaehlfall): ohne
`--- seriell` 4 von 4 gefallen, mit 0 von 4.

## Eigener Ordner je Sammlung (2026-12-14)
In Rauchzeichen fiel `dhrt test tests` dreimal hintereinander, jedes Mal
anders ("Kann fall_0\fall.dh nicht lesen", ein Lexer-Fehler mitten in der
Datei); einzeln war alles gruen. Ursache: der Arbeitsordner hiess
`dhrt_test_<pid>_<stamm>`, und zwei Sammlungen namens `buchformate.dhtest` in
verschiedenen Ordnern teilten ihn sich -- seit die Sammlungen nebeneinander
laufen (2026.35), ueberschrieben sie sich die Dateien, und wer zuerst fertig
war, raeumte der anderen den Ordner weg. Hier im Repo gibt es
`handles.dhtest` zweimal. Jetzt steht eine laufende Nummer im Namen
(`dhrt_test_<pid>_<nr>_<stamm>`, `main.rs::sammlung_laufen`) -- keine
Pruefsumme des Pfads, denn dieselbe Datei darf auch zweimal genannt sein. Der
Stamm ist nur noch fuers Auge und auf 24 Zeichen gekuerzt (MAX_PATH). Fall
"gleichnamige sammlungen stoeren sich nicht" in
`tests/pruef/werkzeugkette/dhrt_test_format.dhtest`, mit eigenem Temp-Ordner,
der das Aufraeumen mitprueft. Gegenproben: Nummer immer 0 -> der Fall faellt
(3 von 3); Wurzel nicht geloescht -> er faellt an der Zeile des Temp-Ordners.

## Bilder ohne OpenGL: das Bildlager (2026-12-16)
Gefunden am Installer von Ahnenglut (GTK-Oberflaeche ueber das Modul `gtk`,
Berichte als PDF, Seiten ueber `PDF_PREVIEW` als Bilder): auf dem
Windows-Laeufer von GitHub ohne OpenGL 3.3 scheiterte schon
`IMAGE_FREE(IMAGE_NEW(1, 1))` mit „Kein Fenster moeglich“ -- das erste Bild
legt ohne SCREEN ein verstecktes Fenster an, nur fuer den GL-Kontext. Der
dort gesetzte Umweg `DHRT_NO_GRAPHICS=1` half nicht: den Schalter liest nur
`dhrt test` (Faelle ohne Grafik-Feature ueberspringen), die Laufzeit nicht.

Jetzt waehlt das erste Bild ohne SCREEN zwischen Grafik und Bildlager
(`Vm::bilder_wecken`, `bildlager.rs`): geht kein Fenster auf, rechnet das
Lager IMAGE_NEW, LOADIMAGE, IMAGE_FROM_BUFFER, die SVG-Befehle, IMAGE_SAVE,
IMAGE_TO_BUFFER, IMAGE_FREE, Breite/Hoehe, IMAGE_SCALE, IMAGE_CROP,
IMAGE_COPY, GETPIXEL/GETALPHA, dazu PDF_PREVIEW, PDF_IMAGE und die Bilder
eigener Module -- mit einer Warnung. Was eine Textur braucht, bleibt ein
Fehler „Kein Fenster moeglich“, SCREEN ebenso. Die Rechnungen sind freie
Funktionen in `graphics.rs` geworden (`bild_leer`, `bild_speichern`,
`bild_skaliert`, `pdf_vorschau_bild` ...), die beide Wege nehmen. PDF_PREVIEW
weckt die Bilder selbst; Programme brauchen das `IMAGE_NEW(1, 1)` davor
nicht mehr (es war seit #713 schon ueberfluessig, wo es ein Fenster gab).

Funde unterwegs:
- raylibs `MeasureTextEx` misst eine Schrift mit `texture.id == 0` als leer;
  ohne GL hat jede Schrift die 0, und die Vorschau blieb ohne Text. Die
  Schriften der Vorschau tragen ohne Fenster die Kennung `OHNE_TEXTUR`
  (sola-raylib gibt ohne Fenster nur die Zeichendaten frei). Die
  Pixelschrift erkennt raylib an derselben Textur-ID und vergroessert sie
  Punkt fuer Punkt; mit Kennung haette es geglaettet -- darum setzt
  `text_bild_ohne_textur` sie von Hand wie raylib mit Fenster.
- Die Warnung beim Wechsel ins Lager sagte zuerst „Kein Fenster moeglich“.
  Daran erkennt `dhrt test` eine Maschine ohne Bildschirm und uebergeht
  einen FALLENDEN Fall -- jeder falsch gerechnete Bild-Fall waere nur
  „uebersprungen“ gewesen, auch in den eigenen Pruefungen. Jetzt sagt die
  Warnung „kein Fenster“, nur der Fehler eines nicht gerechneten Befehls
  behaelt die Worte.
- Die Zeile fuehrt die VM nur fuer wenige Befehle mit (`braucht_zeile`);
  die Warnung nennt darum den Befehl, keinen Ort.

Pruefung in `tests/pruef/laufzeit/kein_fenster.dhtest` (mit
`DHRT_NO_WINDOW`): die Grundbefehle im Lager samt Handle-Regeln, und die
PDF-Vorschau einmal mit, einmal ohne Grafik als dasselbe PNG (Text in
Serif, gedrehter Text, Kreis, Bild). Sechs Gegenproben, je genau ein Fall
fiel: Einstieg ins Lager aus, PDF_PREVIEW nur mit Fenster, Schrift ohne
Kennung, Pixelschrift geglaettet, LOADIMAGE ohne Pfad-Cache, kein eigener
Fehler im Lager.

## Stumme Abstuerze bei vielen Fenstern (2026-12-29)

Tiefenlicht-Faelle endeten mit -1073741819 ohne Meldung, sobald vier Laeufe
der Sammlung zugleich liefen. Verdaechtigt waren kalte Shader und die neue
Exe; ueber 100 Starts mit frischem Shader oder frischer Exe widerlegten beides.
Gleichzeitig liefen aus einer anderen Sitzung Dutzende Spielfenster: bei rund
60 Fenstern war der zugesagte Speicher zu Ende. Ein kleiner Debugger (ctypes)
zeigte die Stelle -- `GenImageFontAtlas`/`ImageFromImage` in raylib schreiben
in ein ungeprueftes malloc, manchmal traf es `nvoglv64.dll`. Nachstellen laesst
es sich ohne vollen Rechner: ein Job-Objekt begrenzt EINEN Prozess (Tiefenlicht
braucht 207 MB).

`absturz.rs` meldet seither jeden Absturz. Zwei Funde beim Bauen:

- `SetUnhandledExceptionFilter` allein schweigt, wenn erzeugter Maschinencode
  auf dem Stapel liegt (Rufer der FFI, Bereiche des JIT): ohne Abwickeldaten
  findet Windows den Weg nach oben nicht und beendet den Prozess, ohne den
  Faenger zu fragen. Darum geht `vorab` (vektorisierter Behandler) den Stapel
  selbst hinauf und meldet nur, wenn er an solchem Code endet und vorher keine
  fremde Bibliothek einen Behandler hat -- `IsBadReadPtr` faengt seinen
  Zugriffsfehler selbst und muss still bleiben.
- `#[link(name = "user32")]` fuer `MessageBoxW` stritt sich mit raylib um
  `ShowCursor` (LNK2005); ueber die `windows`-Crate geht es.

Offen: was das Programm zuvor PRINTete, geht beim Absturz verloren, wenn die
Ausgabe umgeleitet ist (der Puffer liegt in Rust). Pruefung in
`tests/pruef/laufzeit/abstuerze.dhtest`, vier Gegenproben.

## Die Zeitgrenze zaehlte das Warten mit (2026-12-30)

In der CI fiel ab und zu ein Fall mit "Zeitgrenze von 300 s ueberschritten
(Hauptlauf)": sechsmal seit 2026-12-11, jedes Mal ein anderer, unter Ubuntu und
Windows, immer aus einer Modul-Sammlung (`modul_gtk`, `modul_hop` ...). Seit die
Sammlungen nebeneinander laufen, startet jede bis zu so viele Faeden, wie es
Plaetze gibt, und die meisten warten in `platz_nehmen` -- die Frist rechnete
`sammlung_laufen` aber VOR dem Warten aus. Auf den Laeufern (vier Plaetze, ueber
200 Modulbauten mit cargo) wartete ein Fall Minuten: `modul_liste`, ein Fall,
allein 0,7 s, stand dort mit bis zu 114 s in der Bilanz. Jetzt beginnt die Frist
hinter `platz_nehmen`. Die Protokolle nennen die Wartezeit nicht; bewiesen ist
der Fehler im Laeufer (acht Schlaf-Faelle von je 4 s mit Grenze 10 s: eine Sammlung
allein gruen, vier nebeneinander 16 von 32 gefallen), nicht jeder einzelne der
sechs. Faellt danach noch einer, haengt er oder ist selbst zu langsam.
