# Drachenhauch 2026.60

*Die Notizen zu dieser Fassung. Eigene Module erscheinen jetzt ohne
Fassung: Jedes hat eine feste Adresse, und ein neuer Stand braucht keine
neue Laufzeit mehr. Module dürfen eingebaute Befehle rufen und Werte jeder
Art zurückgeben. Der Notensatz bekommt einen ganzen Noteneditor, das
Jump-and-Run-Modul hop wächst auf 34 Stufen.*

## Was sich für bestehende Programme ändert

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

## Neu in dieser Fassung

**Module ohne Fassung** ([Handbuch](../eigene-module.md#module-veröffentlichen-ohne-fassung))
-- Ein Tag `modul-<name>-<n>` baut das Modul für Windows, Linux (x86_64 und
aarch64) und macOS und legt zwei Releases an: `modul-<name>-<n>` hält
diesen Stand für immer, `modul-<name>` ist die feste Adresse, die immer
den neuesten zeigt. Keines davon wird zum „Latest“ der Laufzeit. Alle 13
Module sind so veröffentlicht; ein Fehler in einem Modul wartet nicht mehr
auf die nächste Fassung.

**Schnittstelle 4 für eigene Module**
([Handbuch](../eigene-module.md#schnittstelle-4-befehle-der-laufzeit-werte-jeder-art))
-- Ein Modul ruft eingebaute Befehle beim Namen (`Ruf::laufzeit`), gibt
gemischte und verschachtelte Felder, MAPs, Tupel und Werte der Laufzeit
(VEC2, Bilder) unverändert zurück, liest sie rekursiv und kann einen Wert
über den Befehl hinaus halten. Was dabei Drachenhauch-Code ausführen lässt,
braucht wie bei Schnittstelle 3 `AS FUNCREF` oder `ruft_code!`.

**Notensatz: score, Stufen 11 bis 27, und ein Noteneditor**
([Handbuch](../eigene-module.md)) -- `examples/notensatz/editor.dh` schreibt
Noten mit Maus, Tasten oder MIDI-Tastatur, öffnet und sichert MusicXML, ABC,
MIDI und Notentext, zeigt Seiten, druckt, mischt die Instrumente, hilft beim
Üben (langsamer, in Schleife, mitspielen) und spricht Deutsch oder Englisch.
Das Modul selbst kann dazu freie Takte und Vierteltöne, Triolen über den
Taktstrich, MIDI-Dateien als Noten, Rückgängig, Kopieren und Einfügen,
Metronom und Vergleich mit dem Gespielten, Akkorde finden und benennen,
Fermaten, Lautstärke und Panorama je Instrument, Arrangieren
(`SCORE_EXPLODE`, `SCORE_REDUCE`, `SCORE_PIANO_REDUCTION`), eine Prüfung des
Satzes (Umfang, Parallelen), eine Begleitung aus den Akkordsymbolen, die
Suche nach einem Motiv und eine zweite Stimme zur Melodie. Alle seine
Meldungen gibt es jetzt auch englisch. 129 Befehle (68).

**Jump-and-Run: hop, Stufen 4 bis 34** ([Handbuch](../modul-hop.md)) -- bis
zu vier Spieler zugleich, Kisten zum Schieben und Werfen, Seile zum
Schwingen, an Kanten festhalten, Plattformen, die um Ecken fahren, unter der
Figur wegfallen oder im Wechsel fest und durchlässig sind, Luft, die beim
Tauchen knapp wird, Power-ups ohne Programmzeile, Gleiten, Stampfen,
Schießen, Eis, Schwung und Rollen, Wetter, Gegner an Wänden und Decken,
Bosse mit Phasen, geheime Räume, Loopings, Ringe, Räder, Wippen, Kanonen,
Reittiere und eine Weltkarte; dazu eine fertige Zeichenhilfe (`hop/view.dh`)
und ein Editor zum Malen der Level (`hop/editor.dh`). Das Beispiel
`examples/laternenwald` nutzt das meiste davon. 102 Befehle (65).

**Kleines in der Laufzeit**

* `ERROR_MESSAGE$(e)` bringt eine mit `CATCH` gefangene Meldung zum Anzeigen
  in die Sprache der Laufzeit, auch die Meldungen eigener Module. Der
  gefangene Text selbst bleibt deutsch, weil Programme ihn vergleichen.
* `GUI_MENU_IS_OPEN()` sagt, ob ein Menü offen ist -- dann gehören die
  Tasten dem Menü, auch wenn `KEY_HIT` sie sieht.

## Unter der Haube

**Zahlen.** 2952 Befehle der Laufzeit (2947) in 57 Modulen, dazu
13 eigene Module mit 624 Befehlen (526); 241 Beispiele auf der obersten
Ebene von `examples/`, **6745 Fälle in 562 Prüfsammlungen** (6678) und
1500 Rust-Testfunktionen (1210).

* `DHRT_MDNS_PORT=0` lässt das System den Anschluss des mDNS-Antworters
  wählen; die Fragen desselben Programms gehen dorthin. Die Prüfsammlung
  braucht dadurch keinen festen Anschluss mehr, an dem Windows-Läufer
  scheiterten.
* `dhrt test` stürzt nicht mehr ab, wenn es eine Zeile nach `IMPORT`
  durchsucht und dabei mitten in einen Umlaut gerät.
* Crates und GitHub Actions auf neuem Stand.

## Was offen bleibt

* Die GTK-Laufzeit für Windows liegt keinem Paket bei (Lizenzfrage); wer
  `gtk` oder `gtk4` nutzt, installiert GTK selbst (etwa aus gvsbuild) oder
  legt es als Beilage neben das Modul.
* Die Module sind unter Windows gebaut und geprüft; Linux und macOS baut
  die CI, mit Fenstern geprüft sind sie dort nicht. Die GL-Wache von
  `gtk4` ist unter Linux gemessen, unter macOS nicht.
* Die englischen Texte des Noteneditors stammen nicht von einem
  Muttersprachler.
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
