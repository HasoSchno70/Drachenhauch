# Drachenhauch 2026.58

*Die Notizen zu dieser Fassung. Sie behebt zwei Abstürze der IDE, bringt
das Modul **nav** (Wege und Figuren in freien 2D-Welten) und die dritte
Stufe des Notensatzes, und ein Modul kann jetzt eine Funktion des
Programms behalten und später rufen -- GTK-Signale rufen damit eine
Funktion, statt ein Kennwort abzulegen.*

## Was sich für bestehende Programme ändert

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

## Behoben

* **IDE: „Plugin-Ordner öffnen“ beendete sie.** Der Befehl öffnet jetzt
  den Ordner; geht das nicht, steht der Grund in der Statuszeile.
* **IDE: Nach dem Schließen eines Reiters beendete sie die nächste
  Prüfung einer Datei.** Betrifft 2026.57 und frühere Fassungen.

## Neu in dieser Fassung

**Navigation: nav** ([Handbuch](../modul-nav.md)) -- ein Navigationsnetz
aus Umriss und Hindernissen, der kürzeste Weg um Ecken, Sichtlinien, und
Figuren, die ihrem Weg folgen und einander ausweichen. Hindernisse gehen
an und aus (eine Tür). Gleiche Eingaben ergeben auf jedem System gleiche
Lagen. 42 Befehle, Beispiel `examples/gaststube`.

**Notensatz: score, dritte Stufe** ([Handbuch](../eigene-module.md)) --
Titel, Komponist und Dichter über dem Stück, Liedtext in bis zu vier
Strophen, Seiten und Umbrüche von Hand, und `SCORE_FROM_NOTES`: ein
Notenbild aus gespielten Tönen, etwa aus einer MIDI-Datei. Fünf neue
Befehle. Der [Notenblatt-Editor](../score-editor.md) zeigt sein Stück
damit gesetzt wie gedruckt (Ansicht → Gesetzt anzeigen, Strg+G).

**GTK mit Funktionen** -- `GTK_CONNECT` und `GTK_TIMEOUT` (und die
`GTK4_`-Formen) nehmen statt des Kennworts auch eine Funktion. Das Signal
ruft sie sofort und mit dem Widget; TRUE aus ihr ist die Antwort an GTK.

**Für Modulautoren: Schnittstelle 3**
([Handbuch](../eigene-module.md#schnittstelle-3-funktionen-halten-handle-nummern))
-- eine Funktion des Programms halten und später rufen, Handles anlegen,
ohne sie zurückzugeben, ein bestehendes zurückgeben, Handles an Rückrufe
geben. Verschachtelte Rückrufe sind festgelegt.

Alle eigenen Module hängen als ZIP an diesem Release und stehen im
[Paketverzeichnis](https://hasoschno70.github.io/Drachenhauch/de/paketverzeichnis.html):
`dhrt paket suche navigation` findet nav, `dhrt paket suche notensatz`
den Notensatz.

## Unter der Haube

**Zahlen.** 2947 Befehle der Laufzeit (unverändert) in 57 Modulen, dazu
zehn eigene Module mit 348 Befehlen (neun mit 301); 241 Beispiele auf der
obersten Ebene von `examples/` (unverändert), **6646 Fälle in 556
Prüfsammlungen** (6630 in 554) und 1037 Rust-Testfunktionen (1003).

* macOS fährt in der CI nur noch einen Job je Push, weil GitHub dort oft
  keinen Läufer fand.

## Was offen bleibt

* Die GTK-Laufzeit für Windows liegt keinem Paket bei (Lizenzfrage); wer
  `gtk` oder `gtk4` nutzt, installiert GTK selbst (etwa aus gvsbuild) oder
  legt es als Beilage neben das Modul.
* Die Module sind unter Windows gebaut und geprüft; Linux und macOS baut
  die CI, mit Fenstern geprüft sind sie dort nicht.
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
