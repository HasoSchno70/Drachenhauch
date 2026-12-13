# Entwurf: ein Notensatz-Modul (`score`)

Stand 2026-11-30. Ziel: ein Notensatzprogramm, das über MIDI oder den
eigenen Klang abspielt. Die Frage hier ist, was ein eigenes Modul in Rust
(Schnittstelle 2, [eigene-module.md](../eigene-module.md)) dazu beitragen
soll, was besser Drachenhauch bleibt -- und was Stufe 1 davon baut.

**Stufe 1 ist gebaut** (unten, „Stufen“): `rust/module/score/`, Prüffall
`tests/pruef/werkzeugkette/modul_score.dhtest`, Beispiel
`examples/notensatz/main.dh`. Beim Bauen wich ab bzw. fiel auf:

- **y = 0 ist die Oberkante des höchsten Zeichens**, nicht die oberste
  Linie -- sonst hätte jedes Programm negative y (Schlüssel, hohe Noten)
  erst suchen müssen.
- **Der Vorschub der Zeichen kommt aus der Schriftdatei**, nicht aus
  `FONT_GLYPH_WIDTH` (das rundet über das gerasterte Zeichen, 703,6 statt
  711 beim G-Schlüssel). Die Maße der Tinte stimmen mit der Datei auf die
  Einheit überein; der Test `tafel_passt_zur_schrift` hält das fest.
- **Fähnchen, Punkte, Balken und Bögen sind Dreiecke**, keine Zeichen: die
  Schrift hat Fähnchen nur für den Hals nach oben (die „combining flags“),
  und Bögen und Balken hängen ohnehin an den Lagen der Noten.
- **Das Beispiel liegt in einem Unterordner** (`examples/notensatz/`) und
  übersetzt nur mit der gebauten Bibliothek daneben. `dhrt_check.dhtest`
  übergeht darum Programme, die ein eigenes Modul aus `rust/module/`
  importieren; `modul_score.dhtest` baut das Modul und prüft sie. In
  `examples/kategorien.json` steht es nicht (die IDE zeigte sonst ein
  Beispiel, das ohne Bau nicht läuft).
- **Die Modul-Probe** (`.github/workflows/modul-probe.yml`) baut `score` auf
  allen vier Systemen und lässt seine Rust-Tests laufen. Seit 2026.57
  baut `release.yml` es ebenso als `drachenhauch-modul-score.zip` (Job
  `modul_score`), und es steht im Paketverzeichnis.

**Stufe 2a ist gebaut: Akkorde und MusicXML** (Rest von Stufe 2 unten).
Dabei wich ab bzw. fiel auf:

- **Ein Akkord ist ein Element mit mehreren Köpfen**, jeder mit eigenem
  Haltebogen (`<c4~ e g>/2` bindet nur das c, `<c4 e g>/2~` alle). Bögen
  verbinden Köpfe gleicher Höhe; die Ereignisse ziehen sie je Ton
  zusammen.
- **Satz:** Hals nach der weitesten Note (auch über eine Balkengruppe),
  Sekunden von der Kopfseite her auf die andere Seite des Halses,
  Vorzeichen in Spalten von oben (eine Spalte erst ab einer Sexte
  Abstand), Balken am Kopf gemessen, der ihm am nächsten liegt; Bögen im
  Akkord: untere Hälfte nach unten, obere nach oben, an punktierten Noten
  hinter den Punkten.
- **Kein `quick-xml`, sondern ein eigener kleiner XML-Leser** (~150 Zeilen):
  MusicXML braucht nur Elemente, Attribute, Text, CDATA und Entitäten; so
  hängt das Modul an keiner API, die sich zwischen Fassungen ändert (bei
  quick-xml mehrfach geschehen). Geschrieben wird mit `format!`.
- **Gelesen wird EINE Stimme**: ein Teil (`part`, `SCORE_PARTS` nennt sie),
  darin System 1 und die erste `<voice>`, die vorkommt; `<backup>` und
  andere Stimmen fallen weg, Gnadennoten auch. Ein Auftakt wird zum vollen
  Takt aufgefüllt (das Modell kennt keinen Auftakt). Was das Modell nicht
  kann -- Triolen, Wechsel von Takt, Tonart oder Schlüssel mitten im Stück,
  Vierteltöne -- ist ein Fehler mit der Taktnummer der Datei, kein stilles
  Weglassen. Tempo zählt nur vor der ersten Note.
- **Ein Auflösungszeichen ohne `cautionary`** ist kein erzwungenes Zeichen:
  andere Programme schreiben `<accidental>` an jede Note, die eins zeigt;
  die Regeln setzen es ohnehin. Nur ein Vorsichtszeichen wird zu `n`.
- **`.mxl` über die Crate `zip`**, aber nur mit miniz (`deflate-flate2`):
  das Merkmal `deflate` brachte zopfli und zlib-rs mit, die Bibliothek
  wuchs von 264 auf 947 KB; so sind es 634 KB.

**Stufe 2b ist gebaut: mehrere Stimmen und Triolen.** Dabei wich ab bzw.
fiel auf:

- **Stimmen im Notentext über `voice=n`** (1 bis 4), nicht wie LilyPond
  `<< { } \\ { } >>`: jede Stimme beginnt am Anfang, `|` und `R` rechnen in
  ihr; `s/4` ist Luft (LilyPonds Platzhalter). Eine Stimme, die fehlt oder
  später einsetzt, ist im Satz unsichtbar -- nicht eine Kette von
  Ganztaktpausen.
- **Mehrstimmig je Takt**: nur wo im Takt mehr als eine Stimme sichtbar ist,
  zeigen die Hälse nach der Stimme (1 und 3 oben, 2 und 4 unten), rücken
  die Pausen auseinander (und weichen Noten der anderen Stimme in ganzen
  Linienabständen aus), stehen Punkte der unteren Stimme unten; sonst sind
  die Hälse frei wie einstimmig.
- **Spalten über alle Stimmen**: der Abstand richtet sich nach der Zeit bis
  zum nächsten Einsatz irgendeiner Stimme, Vorzeichen nach dem breitesten
  Teil der Spalte. Zwei Stimmen eine Sekunde (oder weniger) auseinander:
  die obere rückt nach rechts; gleiche Köpfe im Einklang teilen sich einen.
- **Triolen `{3 c/8 d e}`, allgemein `{5:4 …}`**, nicht ineinander, nicht über
  den Taktstrich. Die innere Auflösung stieg dafür von 960 auf 6720 Ticks je
  Viertel (960 · 7), damit Triolen, Quintolen und Septolen bis zur
  Vierundsechzigstel aufgehen; nach außen (Viertel, MusicXML-`divisions`)
  ändert sich nichts. Am Balken steht nur die Zahl, sonst Klammer mit Zahl.
- **MusicXML**: alle Stimmen von System 1 in der Reihenfolge ihres
  Auftretens; Triolen über `<time-modification>`, Gruppen nach `<tuplet>`
  oder, ohne Marken, nach `ist` Noten des ersten Werts. Eine markierte
  Gruppe über den Taktstrich ist ein Fehler, eine unmarkierte am Taktende
  nur unvollständig.

**Stufe 2c ist gebaut: Artikulation, Legatobögen, Takt- und Tonartwechsel,
Wiederholungen, mehrere Systeme, Befehle für Editoren.** Dabei wich ab bzw.
fiel auf:

- **Taktgrenzen sind Daten, Takte nicht:** was an einer Grenze steht
  (Taktart, Tonart, `|:`, `:|`, `[1`, `]`, `||`), hält das Stück in einer
  Tafel nach dem Tick; welcher Takt wo beginnt, rechnet `takt_an` daraus.
  Ein Taktwechsel geht nur in der Stimme, die zuerst geschrieben wird (an
  einer Stelle, die keine andere Stimme schon überschritten hat) -- sonst
  würden ihre schon geprüften Taktstriche ungültig. Die anderen Stimmen
  dürfen denselben Wechsel wiederholen.
- **Systeme als Stellen**: Stimme = System · 4 + Stimme im System; `staff=2`
  wählt das System (darin Stimme 1), `voice=` die Stimme darin. Ein neues
  System hat den Violinschlüssel, `clef=` gleich dahinter setzt ihn. Die
  erste Stimme jedes Systems ist immer da (sonst Ganztaktpausen). In
  `SCORE_EVENTS` zählt die Stimme ab 0, System 2 ab 4.
- **Wiederholungen beim Abspielen ausgeschrieben**: Ereignisse,
  `SCORE_BEATS` und `SCORE_CURSOR` rechnen in gespielter Zeit, der
  Spielkopf springt mit zurück. Eine Klammer reicht bis `]`, `:|`, zur
  nächsten Klammer oder zum nächsten `|:`; ohne `|:` geht `:|` zum Anfang.
  Verschachtelte Wiederholungen kann das Modul nicht (D.C./D.S. seit 2d).
- **Artikulation** steht gegenüber dem Hals, mehrstimmig von der anderen
  Stimme weg; Staccato und Tenuto im System in einem Zwischenraum, Akzent,
  Marcato und Fermate außerhalb; die Fermate immer oben (außer in einer
  unteren Stimme). Das Marcato zeichnet das Modul als Keil aus Dreiecken:
  das Zeichen von Noto Music zeigt nur nach oben. Im Klang: Staccato halb
  so lang, Akzent +16, Marcato +24 Anschlag.
- **Legatobögen** über Kopf oder Halsende, so hoch, dass die Noten
  dazwischen frei bleiben; einer je Stimme zugleich (seit 2d ineinander),
  er darf über mehrere `SCORE_ADD` laufen.
- **Die geschweifte Klammer** vor zwei Systemen besteht aus Kurven, nicht
  aus dem Zeichen U+1D114: gestreckt auf die Höhe zweier Systeme würde es
  zwei Linienabstände breit.
- **Befehlsnamen nach `docs/builtins-namen.md`**: `SCORE_SET_STAFF`,
  `SCORE_STAFF_COUNT`, und für die Befehle aus 2b neue Namen
  `SCORE_SET_VOICE`/`SCORE_VOICE_COUNT` (die alten bleiben). Statt des
  geplanten `SCORE_HIT` heißt der Treffertest `SCORE_NOTE_AT` -- `_HIT`
  heißt „in diesem Bild gedrückt“.
- **Ein Punkt hinter „1.“ ist ein Punkt aus Dreiecken**: als Textzeichen
  blies das Programm ihn auf die Höhe der Ziffer auf.

**Stufe 2d ist gebaut: Schlüsselwechsel, Vorschlagsnoten, Balken über zwei
Systeme, verschachtelte Bögen, D.C./D.S.** Dabei wich ab bzw. fiel auf:

- **Schlüsselwechsel** (`clef=` mitten im Stück) hält das Stück je System
  und Tick; jede Stimme des Systems liest ihn (`schluessel_an`). Klein
  (drei Viertel) vor der Note, an einer Taktgrenze vor dem Taktstrich (am
  Zeilenende zeigt er die nächste Zeile an); der Kopf der Zeile hat den
  geltenden. Im Text trägt ihn die erste Stimme des Systems, die an der
  Stelle eine Grenze zwischen Elementen hat. MusicXML: `<clef>` in
  `<attributes>` mitten im Takt, das Lesen verfolgt dafür die Stelle im
  Takt (`<backup>`, `<forward>`).
- **Vorschlagsnoten** (`{grace …}`, durchgestrichen `{grace/ …}`) hängen an
  der nächsten Note und nehmen ihr die Zeit vorn weg (lang: die geschriebene
  Dauer, höchstens die Hälfte; durchgestrichen: kurz). Im Satz klein (0,6),
  mit Balken oder Fähnchen, Hals nach oben; Vorzeichen zählen für den Takt.
- **Balken über zwei Systeme** (`cross=2`): die Note bleibt in ihrer Stimme
  (Klang, Balkengruppe), steht aber im anderen System. Oben zeigen die Hälse
  nach unten, unten nach oben, der Balken liegt waagerecht dazwischen --
  gezeichnet erst, wenn die Systeme liegen (Bögen und Triolen über zwei
  Systeme seit 2e). MusicXML: `<staff>` je
  Note; beim Lesen ist eine Note mit anderem `<staff>`, deren Stimme gleichen
  Namens im anderen System genau bis hier reicht, eine solche Note.
- **Bögen ineinander** (`((`, bis vier): wie ein Stapel -- an einer Note
  schließen erst die inneren, dann öffnen neue; der äußere Bogen rückt je
  inneren um 0,7 nach außen. MusicXML numeriert nach der Tiefe; überkreuzte
  Bögen aus fremden Dateien werden ineinander gelegt.
- **Segno, Coda, Fine, D.C./D.S.** (`segno`, `coda`, `tocoda`, `fine`, `dc`,
  `ds`) stehen an Taktgrenzen wie die Wiederholungen. Nach dem Sprung gelten
  die Wiederholungen nicht mehr und nur die letzte Klammer erklingt; ein
  Sprung je Stück. Die Texte („D.C. al Fine“) sind **Wörter**: Schrift 2 in
  `SCORE_GLYPHS` zeigt mit dem Code auf `SCORE_WORDS`, rechtsbündig, die
  Grundlinie bei y -- als Textzeichen (Schrift 1) würde das Programm jeden
  Buchstaben auf dieselbe Höhe aufblasen, und die Breite eines Worts kennt
  nur das Programm. MusicXML: das Zeichen bzw. die Worte und `<sound>`;
  gelesen wird nach `<sound>` (Worte allein bedeuten nichts).

**Stufe 2e ist gebaut: Ankündigung am Zeilenende, Halte- und Legatobögen
und Triolenklammern über zwei Systeme.** Dabei wich ab bzw. fiel auf:

- **Ankündigung** (Warnvorzeichnung): beginnt eine Zeile mit einem Wechsel
  von Tonart oder Taktart, steht er auch hinter dem letzten Taktstrich der
  Zeile davor, mit den Auflösungszeichen wie mitten in einer Zeile; die
  Linien laufen bis dahin weiter. Der Umbruch rechnet den Platz mit ein
  (ein Takt, der nur ohne Ankündigung passte, rückt in die nächste Zeile).
  Haltebögen, Legatobögen und der Spielkopf enden am Taktstrich, nicht am
  Ende der Linien. Ein Schlüsselwechsel stand schon vorher vor dem Taktstrich.
- **Über zwei Systeme** gezeichnet wird erst, wenn die Systeme einer Zeile
  untereinander liegen (wie die Kreuzbalken): `legato_zeichnen` und
  `tuole_zeichnen` bekommen je Teil die Lage seines Systems mit. Dorthin
  gehört auch jeder Bogen und jede Triole an einem Kreuzbalken, selbst in
  einem System: dessen Hälse kennt erst die Zeile (`kreuz_balken` gibt ihre
  Enden in die Teile zurück).
- **Ein Bogen von System zu System ist steil**: senkrecht gewölbt und dick
  (wie `bogen`) wäre er fast ein Strich -- `bogen_quer` wölbt quer zur
  Sehne. Ein Haltebogen über den Zeilenumbruch hat seine zweite Hälfte im
  System der Note, an der er endet.
- **Triolen über zwei Systeme** stehen immer mit Klammer über allem: die
  Zahl allein am Kreuzbalken stieße an die Hälse von oben.
- Noten, die mit `cross=` hinüberkommen, sind im anderen System die Stimme
  auf der Seite, von der sie kommen: die eigene einzige Stimme nimmt die
  andere (Hälse, Bögen, Pausen). Vorher galt nur die Nummer der Stimme, und
  beide schoben sich nach oben. Eine Ganztaktpause weicht aus, was in der
  Mitte des Takts steht, außerhalb des Systems mit eigener Hilfslinie.

**Stufe 3 ist gebaut: Titel, Seiten, Liedtext, Notation aus gespielten
Tönen und „gesetzt anzeigen“ in 199.** Dabei wich ab bzw. fiel auf:

- **Titel** (`title=` `subtitle=` `composer=` `lyricist=`, `SCORE_SET_INFO`)
  stehen über der ersten Zeile als Wörter in drei Ausrichtungen (Schrift 2
  bis 4): mittig für Titel und Untertitel, linksbündig der Dichter,
  rechtsbündig der Komponist. Text in Anführungszeichen ist ein Wort für
  den Notentext; `%` darin ist kein Kommentar.
- **Seiten**: `SCORE_LAYOUT(…, page_height)` stapelt die Zeilen und rückt
  eine, die über die Grenze ginge, auf die nächste Seite (außer sie ist
  allein auf ihrer); `break`/`pagebreak` an einem Taktstrich erzwingen es.
  Die Seiten liegen untereinander, Seite p ab p × page_height -- das
  Programm teilt sie beim Drucken.
- **Liedtext**: die Silben hängen an den Noten (ein Haltebogen-Zweitton
  nimmt keine), werden beim `hinzu` aus einer Warteschlange je Strophe
  verteilt und als Folge mit `lyrics=` wieder geschrieben, wo eine Note
  ohne Silbe die Folge unterbricht. Die Breite einer Silbe schätzt der
  Satz mit 0,58 Linienabständen je Zeichen (das Programm misst erst beim
  Zeichnen); lange Silben verbreitern die Spalte. MusicXML: `<extend/>`
  ohne `type` (MuseScore) setzt das Melisma fort, bis eine Note mit eigener
  Silbe oder eine Pause kommt.
- **Notation aus gespielten Tönen** (`SCORE_FROM_NOTES`, `aus_midi.rs`):
  je Viertel gerade oder als Triole, die Triole nur, wenn sie deutlich
  besser passt (halber Fehler) -- sonst wurden ungenau gespielte Achtel zu
  Triolen. Zu lange Töne enden am nächsten Anschlag derselben Stimme,
  Lücken unter einem Raster werden geschlossen (Legato); ohne das zerfiel
  jede gebundene Melodie in Pausen und Stimmen. Die höhere Stimme ist
  Stimme 1, auch wenn die tiefere früher einsetzt. Tonart nach
  Krumhansl-Kessler, bei Gleichstand die mit weniger Vorzeichen.
  Schreibweise: leitereigen nach der Tonart, in Moll der Leitton erhöht,
  sonst nach der Richtung der Melodie. `clefs=` gibt die Schlüssel vor
  (199 hat sie je Spur).
- **Das Beispiel schrieb keine MIDI-Datei mehr**: `MIDI_FILE_ADD_NOTE`
  zählt Kanäle ab 1, `examples/notensatz/main.dh` gab 0 -- M brach mit
  einem Fehler ab. Aufgefallen erst beim Rundweg Stück → `.mid` → Noten.
- **199 und das Modul**: 199 läuft in jeder Installation, das Modul ist ein
  Paket. Ein `IMPORT "score" OPTIONAL` hilft nicht -- fehlt die
  Bibliothek, übersetzen die `SCORE_*`-Aufrufe nicht. Darum setzt ein
  zweites Programm (`examples/notensatz/gesetzt.dh`, `WINDOW_OPEN`), und
  199 fragt vorher `MODULE_AVAILABLE("score")` vom Ordner dieses Fensters
  aus. Dafür kennt `MODULE_AVAILABLE` jetzt auch ein eigenes Modul, das
  `IMPORT` finden würde, ohne es zu laden -- vorher nur geladene.

## Was es schon gibt

| Stück | Was es kann | Was ihm fehlt |
|---|---|---|
| `examples/199_notenblatt.dh` (~2100 Zeilen DH) | Editor: Klick setzt Noten, Ziehen, Rückgängig, Spuren, Instrumente, Abspielen auf einer Audio-Uhr, Tracker-Export, JSON `dhscore-song` | **kein Notensatz**: x ist proportional zur Zeit (`PPB` Pixel je Viertel), kein Zeilenumbruch, Vorzeichen nur „schwarze Taste?“ (kein Vorzeichen der Tonart, keins, das im Takt weiter gilt, kein Auflösungszeichen), Balken nur innerhalb einer ganzen Zahl Viertel, Noten über den Taktstrich werden nicht geteilt, keine Tonart, Taktart fest 4/4 |
| Noto Music (`LOADFONT("noten")`, `schriften.rs`) | Schlüssel, Köpfe, Pausen, Vorzeichen, Fähnchen, Dynamik -- der Unicode-Block „Musical Symbols“ (U+1D100…) und U+266D–266F | **keine SMuFL-Zeichen** (U+E000…, nachgemessen: `FONT_GLYPH_BOX` kennt U+E0A4 nicht), keine Taktart-Ziffern, keine Fähnchen nach unten (nur die „combining flags“, für Hals nach oben gezeichnet) |
| `midifile.rs` (Modul `midi`, in jedem Bau) | `.mid` lesen und schreiben, Spuren, Tempowechsel, Noten als (Start, Dauer, Kanal, Ton, Anschlag, Spur) in Sekunden bzw. Schlägen, `MIDI_FILE_ADD_NOTE`, Abspielen an einem Ausgang (`MIDI_FILE_PLAY`) | nichts über Notation: keine Tonart, keine Schreibweise (Cis oder Des), keine Quantisierung |
| `AUDIO_NOTE`, Audio-Uhr, `190_tracker.dh` | eigener Klang, Planen auf Schlägen (`AUDIO_PLAY_AT`) | -- |

Die Lücke ist also genau der **Satz**: aus Tönen und Dauern ein Notenbild
mit den Regeln des Notenstichs machen. Abspielen, Dateien `.mid` und
Zeichnen kann die Laufzeit schon.

## Was das Modul tut -- und was nicht

Ein Modul kann nicht ins Fenster zeichnen und nicht an den Ton der
Laufzeit (Schnittstelle 2). Das passt: **das Modul rechnet, das Programm
zeichnet und spielt.**

| Vorschlag | Entscheidung |
|---|---|
| Stück als Handle (Stimmen, Takte, Noten, Pausen, Vorzeichen, Bögen, Balken) | **ja**, aber das Handle hält nur, was der Mensch eingibt (Ton mit Schreibweise, Dauer, Haltebogen, Stärke). Takte, Balken, geteilte Noten und sichtbare Vorzeichen sind ERGEBNIS des Satzes, nicht Daten -- sonst muss jede Bearbeitung sie nachführen |
| MusicXML lesen und schreiben | **ja, Stufe 2** -- das ist der Weg zu MuseScore, Finale, Dorico und zu allen Noten im Netz; in DH mit dem Modul `xml` wäre das viel Code für wenig Gewinn |
| `.mid` lesen und schreiben | **schreiben nein** (die Ereignisliste geht direkt in `MIDI_FILE_ADD_NOTE`, drei Zeilen DH). **Lesen als Notation ja, Stufe 3**: das Schwere ist nicht das Dateiformat (hat `midifile.rs`), sondern Quantisieren, Stimmen trennen und Schreibweise wählen -- das gehört ins Modul (es bekommt die Noten über `MIDI_FILE_NOTE` als Feld vom Programm, liest die Datei also nicht selbst) |
| Layout als Feld von Glyphen und Linien | **ja**, aber als Unicode-Zeichen von Noto Music, nicht SMuFL (die Schrift hat keine). Dazu Dreiecke für Balken, Bögen, Fähnchen und Punkte -- alles in Linienabständen, das Programm multipliziert mit seiner Größe |
| Ereignisliste (Zeit, Ton, Länge, Stärke, Spur) | **ja**, in Schlägen (Viertel), wie `MIDI_FILE_ADD_NOTE` und die Audio-Uhr sie wollen; Haltebögen schon zusammengezogen |

**Was besser DH bleibt** (vergleiche 199): die ganze Bedienung (Maus,
Tastatur, Eingabemarke, Werkzeuge, Rückgängig), Instrumente und Klang
(`AUDIO_NOTE`-Presets, Audio-Uhr), das Zeichnen selbst (Farben,
Auswahl, Spielkopf), Dateiauswahl und Projektformat. Das sind Dinge, die
sich je Programm unterscheiden und die DH gut kann. Ins Modul gehört, was
Regelwissen ist und als DH langsam oder lang wäre: Notenstich-Regeln,
Zeilenumbruch, MusicXML, Quantisieren.

Für 199 heißt das: es könnte später das Modul fragen (Layout statt
`xBeat`), behält aber Bedienung und JSON. Nicht in Stufe 1 -- 199 muss
ohne das Modul laufen (es ist ein Werkzeug jeder Installation, das Modul
ein Paket). Seit Stufe 3 zeigt es sein Stück gesetzt in einem zweiten
Fenster, wenn das Modul da ist (oben).

## Rust-Crates

Stand der Suche 2026-11-30 (Lizenzen vor einer Übernahme an der Quelle
nachsehen).

| Crate | Was | Lizenz | Urteil |
|---|---|---|---|
| [`musicxml`](https://docs.rs/crate/musicxml/latest) | MusicXML und `.mxl` lesen/schreiben, vollständige Typen nach dem Schema | MIT (1.0.x; die neueste Fassung nachsehen) | Kandidat für Stufe 2, aber groß (das ganze Schema als Typen). Alternative: `quick-xml` (MIT, liegt schon im Cargo-Cache) und nur die Teilmenge, die das Modell kennt -- vermutlich kleiner und robuster gegen schludrige Dateien |
| [`acorde`](https://docs.rs/crate/acorde/0.4.0) | Partitur-Modell mit MusicXML | MIT OR Apache-2.0 | jung, eigenes Modell -- ansehen, nicht darauf bauen |
| `muxml` | MusicXML | GPL-3.0 | **nein** (Lizenz) |
| [`verovio`](https://docs.rs/verovio) / `verovioxide` | Bindungen an Verovio, die einzige ernsthafte freie Satz-Engine mit Rust-Anschluss; liefert SVG | Verovio selbst LGPL-3.0, braucht C++20 | **nein**: LGPL in einer cdylib, die ein Paket verteilt, C++-Bau auf vier Systemen, mehrere MB, und SVG passt nicht zum Zeichnen mit `TEXT`/`LINE`. Als Maßstab für die Regeln brauchbar |
| `midly` | MIDI-Dateien | MIT/Unlicense | nicht nötig, `midifile.rs` hat das |
| `ttf-parser` | Glyphenmaße aus der Schrift | MIT/Apache | nicht nötig: das Modul kennt die Maße der ~25 Zeichen als Tafel (unten) |

Ergebnis: **Stufe 1 braucht keine fremde Crate** (nur
`drachenhauch_modul`). Stufe 2a nahm nur `zip` für `.mxl` (XML liest ein
eigener kleiner Leser, siehe oben).

## Größe

| | Stufe 1 | mit 2 und 3 |
|---|---|---|
| Rust | ~1500 Zeilen (Eingabe ~300, Satz ~800, Rest Schnittstelle, Tests) | ~5000 (gemessen nach 2c, mit Tests) |
| Bibliothek (release, LTO, strip) | 264 KB (gemessen) | 634 KB mit Akkorden, MusicXML und zip (gemessen, Stufe 2a); 197 KB nach 2c (gemessen unter Windows mit `cargo build --release`) |

Zum Vergleich: `qr` ist mit `image`, `qrcode`, `rqrr` gut 1 MB.

## Die Schnittstelle (Stufe 1 und 2)

Modul `score`, Typ `SCORE`. Der Name ist englisch wie alle Befehle; ein
Spiel mit einer Variablen `score` stört nur, wenn es das Modul auch
importiert.

| Befehl | Was es tut |
|---|---|
| `SCORE_NEW` (text = "") → SCORE | ein Stück aus Notentext (unten) |
| `SCORE_LOAD` (path, part = 0) → SCORE | aus einer Datei: Notentext, MusicXML oder `.mxl` (2a: `part`) |
| `SCORE_PARTS` (path) → ARRAY OF STRING | die Teile einer MusicXML-Datei (2a) |
| `SCORE_SAVE` (score, path) | `.musicxml`/`.xml`, `.mxl` oder Notentext (2a) |
| `SCORE_MUSICXML$` (score) | als MusicXML-Text (2a) |
| `SCORE_ADD` (score, text) | Noten anhängen |
| `SCORE_ADD_NOTE` (score, pitch, beats, tie = FALSE) | ein MIDI-Ton, Dauer in Vierteln; Cis oder Des nach der Tonart |
| `SCORE_ADD_CHORD` (score, pitches, beats, tie = FALSE) | ein Akkord aus MIDI-Tönen (2a) |
| `SCORE_SET_VOICE` (score, voice) | die Stimme im aktuellen System für `SCORE_ADD*` (2b als `SCORE_VOICE`) |
| `SCORE_VOICE_COUNT` (score) → INTEGER | Zahl der Stimmen im aktuellen System (2b als `SCORE_VOICES`) |
| `SCORE_SET_STAFF` (score, staff) | das System für `SCORE_ADD*`, darin Stimme 1 (2c) |
| `SCORE_STAFF_COUNT` (score) → INTEGER | Zahl der Systeme (2c) |
| `SCORE_ADD_REST` (score, beats) | eine Pause |
| `SCORE_TEXT$` (score) | das Stück als Notentext (Rundweg) |
| `SCORE_COUNT` (score), `SCORE_MEASURES` (score), `SCORE_BEATS` (score), `SCORE_TEMPO` (score) | Noten und Pausen, Takte, gespielte Länge in Vierteln (2c: mit Wiederholungen), Tempo |
| `SCORE_LAYOUT` (score, width) → FLOAT | setzt das Stück auf Zeilen der Breite `width` (Linienabstände), liefert die Höhe |
| `SCORE_GLYPHS` (score) | je Zeichen 5 Zahlen: Zeichen, x, y, Größe, Schrift (0 = Noten, 1 = Text) |
| `SCORE_LINES` (score) | je Linie 5: x1, y1, x2, y2, Dicke |
| `SCORE_SHAPES` (score) | je Dreieck 6: x1, y1, x2, y2, x3, y3 (Balken, Bögen, Fähnchen, Punkte) |
| `SCORE_CURSOR` (score, beat) | x, oben, unten des Spielkopfs bei Schlag `beat` (gespielt) |
| `SCORE_EVENTS` (score) | je Ereignis 5: Schlag, Dauer, Ton, Stärke, Stimme -- Wiederholungen ausgeschrieben |
| `SCORE_NOTE_AT` (score, x, y) → INTEGER | die Nummer der Note an einem Punkt des Satzes, -1: keine (2c) |
| `SCORE_NOTE_RECT` (score, idx) | ihr Rechteck im Satz: x, y, Breite, Höhe (2c) |
| `SCORE_NOTE_START` (score, idx), `SCORE_NOTE_BEATS` (score, idx) | Beginn (geschrieben) und Dauer in Vierteln (2c) |
| `SCORE_NOTE_PITCHES` (score, idx), `SCORE_NOTE_VOICE` (score, idx), `SCORE_NOTE_STAFF` (score, idx) | Töne, Stimme, System (2c) |
| `SCORE_NOTE_SET_PITCHES` (score, idx, pitches) | neue Töne, leer = Pause (2c) |
| `SCORE_FREE` (score) | freigeben |

**Warum flache FLOAT-Felder:** die Schnittstelle gibt Felder einer
Elementart zurück, keine Tupel und keine Objekte. Ein Feld je Art mit fester
Satzlänge ist in DH eine Schleife mit `STEP 5`; einzelne Abfragen je Glyphe
(`SCORE_GLYPH` (s, i)) wären hunderte Aufrufe je Bild.

**Koordinaten:** in Linienabständen, y nach unten, y = 0 an der Oberkante
des höchsten Zeichens (das Programm zeichnet ab seinem Rand, ohne erst die
Ausdehnung nach oben zu suchen); `SCORE_LAYOUT` liefert die Höhe. Ein Musikzeichen (Schrift 0) steht mit `TEXT` bei
(x, y) in der Notenschrift der Größe `Größe` × Linienabstand -- das Modul
hat die Oberlänge von Noto Music schon eingerechnet (dieselbe Rechnung wie
`glyphAn` in 199). Ein Textzeichen (Schrift 1, Taktart) ist bei (x, y)
**mittig**, so hoch wie `Größe` -- seine Maße kennt nur das Programm.

### Der Notentext

```
time=3/4 key=G clef=treble tempo=96
d5/4 g4/8 a b c5 | d5/4 g4 g | e5/4 c5/8 d e f# | g5/4 g4~ g/8 r |
```

| Form | Bedeutung |
|---|---|
| `c d e f g a b` (auch `h`) | Ton; groß oder klein |
| `#`, `##`, `b`, `bb`, `n` danach | Kreuz, Doppelkreuz, B, Doppel-B, Auflösung (erzwingt das Zeichen) |
| Ziffer | Oktave wie MIDI: `c4` = eingestrichenes C = 60; fehlt sie, gilt die letzte |
| `/1 /2 /4 /8 /16 /32 /64`, dahinter `.` oder `..` | Dauer, punktiert; fehlt sie, gilt die letzte |
| `<c4 e g>/4` | Akkord (2a): Töne zwischen `<` und `>`, die Dauer dahinter |
| `{3 c4/8 d e}`, `{5:4 …}` | Triole, Quintole (2b), in einem Takt |
| `voice=2`, `s/4` | weitere Stimme, unsichtbare Pause (2b) |
| `staff=2` | weiteres System, `clef=` gleich dahinter (2c) |
| `-.` `--` `->` `-^` `-fermata` | Staccato, Tenuto, Akzent, Marcato, Fermate (2c) |
| `(` `)` | Legatobogen (2c), ineinander (2d) |
| `{grace d5/16 e}`, `{grace/ c5/8}` | Vorschlagsnoten vor der nächsten Note (2d) |
| `cross=2` | die folgenden Noten der Stimme im anderen System (2d) |
| `segno` `coda` `tocoda` `fine` `dc` `ds` | Segno, Coda, Zur Coda, Fine, D.C., D.S. an einer Taktgrenze (2d) |
| <code>&#124;&#124;</code> <code>&#124;:</code> <code>:&#124;</code> <code>:&#124;:</code> `[1` `[2` `]` | Doppelstrich, Wiederholung, Klammern (2c) |
| `~` | Haltebogen zur nächsten Note; im Akkord am Ton oder hinter `>` für alle |
| `r/4` | Pause; `R` füllt den Rest des Takts |
| <code>&#124;</code> | Taktstrich-Probe: ein Fehler, wenn der Takt nicht voll ist |
| `!pp !p !mp !mf !f !ff` | Stärke ab hier (33 … 112), steht unter dem System |
| `!cresc` `!dim` `!end`, `"Am7"`, `8va` … `loco`, `ped` `pedoff`, je auch `@Schläge` später | Gabeln, Akkordsymbole, Oktavierung, Pedal (4) |
| `-tr` `-arp` `-1` … `-5` | Triller, Arpeggio, Fingersatz (4) |
| `time=`, `key=`, `clef=`, `tempo=` | Kopf, nur vor der ersten Note; `key=` als Name (`Bb`, `F#m`) oder Zahl (-7…7); `time=` und `key=` auch an jedem Taktstrich (2c), `clef=` überall (2d) |
| `[1,2` `x3` `sim`, `!cresc.` `above="rit. ---"` `-trline`, `program=` `swing=` | Durchgänge, gestrichelte Linien, Klang (9) |
| `fermata=` `volume=` `pan=` | wie lange eine Fermate hält, Lautstärke und Platz je Instrument (22) |
| `range=c4-a5` | Umfang je Instrument, klingend (24) |
| `tempo=4.=60`, `f#!` `f#?`, `{after …}`, `copyright=` `pages=on` | Tempo mit Notenwert, Vorzeichen zur Vorsicht, Nachschläge, Fußzeile und Seitenzahlen (10) |
| `time=free` `partial=5/4`, `{3 c4/4 {3 d/8 e f } g/4 }`, <code>&#124;dashed</code>, `c#+4` | freie und überlange Takte, Triolen ineinander und über den Taktstrich, besondere Taktstriche, Vierteltöne (11) |
| `-ho` `-po` `-bend1` … `-vib`, `lines=1` | Gitarrentechniken, Schlagzeug auf weniger Linien (12) |
| `bars=4` | so viele Takte je Zeile (13) |
| `names=german`, `text="2. Es war"` | Notennamen unter den Noten, weitere Strophen unter dem Lied (14) |
| `partial=1/4`, `tempo=` überall, `above=` `below=` `mark=` `numbers=on` | Auftakt, Tempowechsel, Texte, Übungszeichen, Taktzahlen (5) |
| `{trem3 c4/2 e}`, `clef=tab` `tuning=` `-s2`, `fig="6 4"`, `written=on` | Tremolo zwischen zwei Noten, Tabulatur, Generalbass, geschriebene Partitur (7) |
| `part="Violine" abbr="Vl."` | mit diesem System beginnt ein Instrument (5) |
| `!ppp` `!fff` `!sf` `!sfz` `!fp` `!sfp`, `time=common` `time=cut` `time=3+2/8` | mehr Stärken, Taktarten als Zeichen und Summe (8) |
| `-stemup` `-stemdown` `-beam` `-nobeam`, `-harm` `-x` `-slash` `-small` | Hals und Balken von Hand, andere Köpfe, Stichnoten (8) |
| `group=3`, `hide=on`, `frames=on` `frame="Am7 x02010"` | eckige Klammer, leere Systeme weglassen, Griffbilder (8) |
| `% …` | Kommentar bis zum Zeilenende |

LilyPond-ähnlich, aber kleiner (absolute Oktaven, keine Befehle mit `\`).
Es ist das Format für Tests, Beispiele und Programme, die Noten als Text
halten; MusicXML (Stufe 2) ist das Austauschformat.

## Was der Satz in Stufe 1 kann

- Taktart, Tonart (Vorzeichen am Zeilenanfang), Violin-, Bass- und
  Altschlüssel.
- Noten über den Taktstrich und nicht schreibbare Dauern (5/8) werden in
  übergebundene geteilt; der letzte Takt wird mit Pausen aufgefüllt; eine
  Pause über den ganzen Takt wird die Ganztaktpause in der Mitte.
- Vorzeichen nach den Regeln: die Tonart gilt, ein Zeichen gilt bis zum
  Taktende in seiner Oktave, Auflösungszeichen, kein Zeichen an einer
  übergebundenen Fortsetzung.
- Hälse nach der Lage (ab der Mittellinie nach unten), bis zur Mittellinie
  verlängert bei Hilfslinien-Noten; Hilfslinien.
- Balken je Schlag (zusammengesetzte Takte: je punktierte Viertel; in 4/4
  Achtel je halber Takt), Richtung nach der weitesten Note, Neigung höchstens
  ein halber Linienabstand, zweite und dritte Balkenlinie samt Stümpfen;
  Fähnchen an Noten ohne Balken.
- Abstände nach der Dauer (Wurzel-artig wachsend), Platz für Vorzeichen,
  Zeilenumbruch nach Takten, Zeilen auf volle Breite gestreckt (die letzte
  nur, wenn sie schon fast voll ist).
- Haltebögen, auch über den Zeilenumbruch (zwei Hälften).
- Punkte (auf einer Linie in den Zwischenraum darüber).
- Dynamik als Zeichen unter dem System.

## Was die Schnittstelle nicht kann

- **Nicht zeichnen:** das Programm muss die drei Felder zeichnen. Bei
  tausenden Zeichen kostet das je Bild einige Millisekunden; ein Programm
  zeichnet das Blatt darum einmal in ein Render-Ziel und nur bei
  Änderungen neu.
- **Keine Schriftmaße der Laufzeit:** das Modul sieht `FONT_GLYPH_BOX`
  nicht. Es hat eine eigene Tafel der Maße von Noto Music (aus
  `FONT_GLYPH_BOX` bei Größe 1787 abgelesen). Wechselt die Laufzeit die
  Schrift, muss das Modul mit (ein Rust-Test vergleicht die Tafel mit
  `daten/schriften/NotoMusic-Regular.ttf`). Textzeichen (Taktart) misst das Programm selbst.
- **Kein Ton:** Abspielen ist Sache des Programms (`AUDIO_PLAY_AT`,
  `MIDI_FILE_*`, `MIDI_SEND`) -- es bekommt die Ereignisse fertig.
- **Keine Ereignisse nötig:** der Satz rechnet im Aufruf (Millisekunden),
  ein Faden lohnt nicht.
- **Kein Treffertest von selbst:** ein Editor braucht „welche Note ist an
  dieser Stelle“ -- das fragt er seit 2c mit `SCORE_NOTE_AT` (score, x, y)
  nach dem letzten Satz.
- Ein Feld zurück hat EINE Elementart; darum Zahlen für Zeichen (Code) statt
  Text.

## Stufen

1. **gebaut**: eine Stimme auf einem System, Notentext, Satz (oben),
   Ereignisse, Rundweg als Text. Keine Akkorde, Triolen, Bögen über mehrere
   Noten (Legato), Artikulation, Wechsel von Takt-/Tonart mitten im Stück.
2. a) **gebaut**: Akkorde (Notentext, `SCORE_ADD_CHORD`, Satz), MusicXML
   lesen und schreiben (`SCORE_LOAD` mit `part`, `SCORE_SAVE`,
   `SCORE_MUSICXML$`, `SCORE_PARTS`, `.mxl`).
   b) **gebaut**: bis zu vier Stimmen auf einem System (`voice=`,
   `SCORE_VOICE`, MusicXML), Triolen und andere N-tolen.
   c) **gebaut**: bis zu vier Systeme (Klavier mit geschweifter Klammer),
   Legatobögen, Artikulation, Takt- und Tonartwechsel, Wiederholungen mit
   Klammern; `SCORE_NOTE_AT` und `SCORE_NOTE_*` für Editoren.
   d) **gebaut**: Schlüsselwechsel, Vorschlagsnoten, Balken über zwei
   Systeme, verschachtelte Bögen, D.C./D.S. (`SCORE_WORDS`).
   e) **gebaut**: Ankündigung von Tonart und Taktart am Zeilenende,
   Halte- und Legatobögen und Triolenklammern über zwei Systeme.
3. **gebaut**: Notation aus MIDI (Quantisieren, Stimmen trennen,
   Schreibweise), Seitenumbruch und Titel, Liedtext; 199 bekommt einen
   Schalter „gesetzt anzeigen“, wenn das Modul da ist.
4. **gebaut**: Crescendo-Gabeln, Akkordsymbole, Fingersatz, Triller,
   Arpeggio, Oktavierung und Pedal (Notentext, Satz, Abspielen, MusicXML);
   `SCORE_NOTE_SET_MARKS` und `SCORE_ADD_SLUR`, mit denen 199 Staccato,
   Fingersatz und Bögen ins gesetzte Fenster übernimmt. Was an einer Stelle
   der Zeit hängt und nicht an einer Note, steht je System und Schlag in
   `Stueck::anweisungen`; über und unter dem System stapelt der Satz die
   Zeichen an der Kante dessen, was schon dort steht (`oberkante`,
   `unterkante`), statt jedem eine feste Höhe zu geben.
5. **gebaut**: Auftakt und geteilte Takte, Tempowechsel mit
   Vortragstexten, Übungszeichen und Taktzahlen, `SCORE_TRANSPOSE`, Dauer
   ändern, Einfügen und Löschen für Editoren, Partituren mit mehreren
   Instrumenten (bis 16 Systeme). Funde:
   - Ein Auftakt ist ein kurzer Takt (`Grenze.kurz`), kein gefüllter; beim
     Lesen von MusicXML ist ein Takt nur kurz, wenn er es in allen Teilen
     ist -- sonst liefen Teile, in denen ein `<forward>` am Ende fehlt,
     auseinander.
   - Transponiert wird in Quinten gerechnet: ein Intervall behält seine
     Schreibweise, auch über einen Tonartwechsel.
   - Transponierende Instrumente stehen in der Partitur klingend da: das
     Modell kennt eine Tonart für alle Systeme. Einzeln gelesen bleibt ein
     Teil, wie er geschrieben ist.
   - Der Auszug übernimmt die Nummern der Triolengruppen und das Tempo, das
     immer im ersten System steht.
   - Das Beispiel plante alle Töne auf einmal; ab ein paar hundert bricht
     `AUDIO_PLAY_AT` ab („zu viele gleichzeitige Klaenge“). Es plant jetzt
     zwei Sekunden voraus.
6. **gebaut**: Tenorschlüssel und oktavierte Schlüssel, Schlagzeug,
   Mehrtaktpausen, Verzierungen, Tremolo, Glissando und Atemzeichen,
   transponierende Instrumente, das Notenblatt als PDF. Funde:
   - Ein Schlagzeugton ist ein Ton mit `trommel`: Stufe und Oktave sagen nur,
     wo er steht. Was mit Vorzeichen, Tonart und Transponieren rechnet, lässt
     ihn aus.
   - Eine Mehrtaktpause ist für den Satz EIN Takt; im Modell bleibt jeder
     Takt, wie er ist -- Spielkopf, Auswahl und Ereignisse merken nichts.
   - Das Pedal hielt in einer Partitur die Töne aller Instrumente.
   - Die Partitur steht klingend, weil eine Tonart für alle gilt; wer nur um
     Oktaven versetzt ist (Gitarre, Kontrabass), steht auch dort wie gelesen.
   - Ein PDF nimmt die Zeichen als Umrisse (`SCORE_GLYPH_OUTLINE`): beim
     Drucken unter Windows ersetzte GDI eine geladene Schrift durch Arial
     (bis 2026.62).
7. **gebaut**: Tremolo zwischen zwei Noten, Tabulatur, Generalbass und eine
   eigene Tonart je Instrument in einer geschriebenen Partitur
   (`SCORE_SET_WRITTEN`). Funde:
   - Ein Tremolo zwischen zwei Noten ist eine Zweiergruppe im Verhältnis 2:1:
     jede steht mit dem Wert da, den beide zusammen dauern. Es erbt damit, was
     Triolen schon können (Takt, MusicXML, Editor).
   - Eine Tabulatur ohne eigene Noten spiegelt das System darüber. MusicXML
     kennt das nicht; dort stehen die Noten doppelt und werden beim Lesen
     wieder eins, sonst klänge alles zweimal.
   - Die Tonart steht weiter nur einmal im Modell, als die des ersten Systems;
     die der anderen folgt aus dem Abstand der Stimmungen. Wer wissen will,
     welche Vorzeichen an einer Note gelten, fragt `tonart_in`, nicht
     `tonart_an`.
   - Das Vorzeichen einer Ziffer gehört zu einem Ton: beim Transponieren wird
     aus dem Kreuz unter d in d-Moll ein Auflöser unter c in c-Moll.
   - `<figured-bass>` hat kein `<offset>`: Ziffern mitten in einer Note stehen
     hinter einer unsichtbaren mit der Zeit davor (`<duration>`).
   - Taktarten standen nur untereinander, solange alle Systeme dieselben
     Vorzeichen hatten; neben Schlagzeug waren sie schon vorher verrutscht.
8. **gebaut**: mehr Stärken (auch für eine Note), Taktarten als C, Alla breve
   und Summe, Hals und Balken von Hand, Köpfe für Flageolett, Kreuz und
   Schrägstrich, Stichnoten, Klammern um Instrumentengruppen, leere Systeme
   weglassen, Griffbilder. Funde:
   - Was eine fremde Datei über Hälse und Balken sagt, wird nur behalten, wo
     der Satz es anders machte; sonst trüge jede gelesene Note vier Zeichen.
   - Der Satz baut jedes System für sich und legt sie dann untereinander.
     Darum fehlt ein leeres System einfach in der Liste `steht`; was über dem
     obersten steht (Tempo, Übungszeichen, Taktzahl), fragt `steht[0]`, nicht
     das System 0.
   - Eine Suche nach dem bequemsten Griff findet bei offenen Akkorden das
     Übliche, bei Barré-Griffen nicht (Cm als x31013). Für die Gitarre steht
     darum eine Tafel davor; gesucht wird der Rest (andere Saiten, Zusätze,
     anderer Basston).
9. **gebaut**: Klammern für mehrere Durchgänge, Wiederholungen mit Anzahl und
   Taktwiederholung, gestrichelte Linien (ein rit. wird wirklich langsamer),
   Triller mit Schlangenlinie, Klang je Instrument und Swing, ABC-Notation,
   ganze Takte einfügen, löschen und kopieren. Funde:
   - ABC wird zu Notentext, den das Modell liest (`abc.rs`). So prüft und kann
     es dasselbe; umgerechnet wird nur, was dort anders gemeint ist: ein
     Vorzeichen gilt im Takt für alle Oktaven, die Tonart färbt jede Note, ein
     zu kurzer Takt ist keiner, der fehlt.
   - In ABC gilt `(AB(B)c)` als zwei Bögen, die sich an einer Note treffen,
     nicht als einer um eine einzelne.
   - Takte ändern heißt, das Stück aus Teilen neu zusammenzusetzen
     (`takte.rs`). An jeder Naht wird verglichen, was im alten Stück dort galt
     und was im neuen gilt; nur der Unterschied wird ein Zeichen.
   - An einer Taktgrenze hängt, was den Takt davor beendet (`:|`, `fine`), und
     was den danach beginnt (`|:`, `key=`). Wird zwischen beiden etwas
     eingefügt, müssen sie sich trennen -- ebenso `!end` und `!cresc`.
   - Ein `sim` hinter einer Naht wird vorher ausgeschrieben, sonst wiederholte
     es einen anderen Takt.
10. **gebaut**: Tempoangaben mit eigenem Notenwert, Vorzeichen zur Vorsicht,
   Nachschläge, Fußzeile und Seitenzahlen, Speichern als MIDI und SVG, und was
   an einem Schlag steht per Befehl (`SCORE_BEAT_SET_MARKS`). Funde:
   - Ein Tempo am Anfang stand nie im Satz. Jetzt steht es da, wenn es einen
     Notenwert nennt oder sich später ändert -- sonst ist es nur die
     Geschwindigkeit, mit der das Stück spielt.
   - In MusicXML ist ein Nachschlag eine Vorschlagsnote, die der Note DAVOR
     Zeit nimmt. Viele Dateien sagen das nicht; vor einer Pause oder einem
     Taktstrich ist es gemeint.
   - Das SVG braucht keine Schrift: die Zeichen kommen als Umrisse, nur die
     Wörter bleiben Text.
   - Was am Schlag gesetzt wird, liest derselbe Leser wie der Notentext, in
     einem leeren Stück, das nur so weit reicht. Geprüft und erlaubt ist damit
     genau dasselbe, und jede neue Angabe geht von selbst.
   - Ein Zeichen an einer Taktgrenze kann den Takt davor beenden (`:|`,
     `fine`) oder den danach beginnen (`|:`, `key=`). Gesetzt wird beides
     zusammen: wer fragt, will wissen, was dort steht.
11. **gebaut**: freie und überlange Takte, Triolen ineinander und über den
   Taktstrich, alte Schlüssel, MusicXML nach Takten geordnet, besondere
   Taktstriche, Vierteltöne, ABC mit Stimmen in einem Takt. Funde:
   - Ein Viertel hat jetzt so viele Ticks, dass auch Gruppen aus 11, 13, 17
     und 19 Noten glatt aufgehen. In MusicXML wäre das als `<divisions>` zu
     groß für andere Programme; geschrieben wird der kleinste Teiler, der
     reicht.
   - `<duration>` in fremden Dateien ist bei großen Gruppen gerundet. Es
     zählt der geschriebene Wert (`<type>`), solange beide zusammenpassen.
   - Die Pfeile an den Vierteltonzeichen von Noto Music sind so klein, dass
     sie in den Notenlinien verschwinden -- das Modul zeichnet sie selbst.
   - Der letzte Taktstrich ist von sich aus ein Schlussstrich; wer dort
     einen anderen schreibt, bekommt ihn auch.
12. **gebaut**: welche Note ein Zeichen zeichnet und welche gerade klingt,
   MIDI-Dateien als Noten, ABC schreiben, Gitarrentechniken, Schlagzeug auf
   weniger als fünf Linien. Funde:
   - Eine MIDI-Datei sagt selbst, wie lang ein Auftakt ist: als Taktart für
     diesen einen Takt. Die eigene schreibt es jetzt auch so, sonst kam der
     Rundweg verschoben zurück.
   - Vielen MIDI-Dateien fehlt die Tonart, sie steht dann als C-Dur da.
     C-Dur gilt darum nur, wenn die Noten nicht widersprechen.
   - Was Aufschlagen, Abziehen und Rutschen verbindet, geht nur auf einer
     Saite. Die Suche nach dem bequemsten Griff nahm sonst für a-b die leere
     Nachbarsaite.
   - In MusicXML liegt E4 auf der untersten Linie, wie viele es auch sind.
13. **gebaut**: Rückgängig und Wiederholen, Ausschnitte kopieren und einfügen,
   Metronomschläge, Gespieltes mit den Noten vergleichen, feste Takte je
   Zeile und volle Seiten bis unten. Funde:
   - Gemerkt wird auf Zuruf (`SCORE_UNDO_PUSH`), nicht bei jedem Befehl: ein
     Programm, das tausend Noten anhängt, merkte sich sonst tausend Stücke.
     Ein Stand, seit dem sich nichts änderte, zählt nicht als Schritt.
   - Ein Ausschnitt ist Notentext. Er lässt sich ansehen, über die
     Zwischenablage reichen und auch von Hand schreiben.
   - Ein Takt `sim` zeigt, was davor steht. Wird dort etwas eingefügt, muss er
     vorher ausgeschrieben werden, sonst ändert er sich mit.
14. **gebaut**: Stelle und Ton zu einem Mausklick, Akkorde erkennen, benennen
   und mitspielen, Notennamen, weitere Strophen unter dem Lied. Funde:
   - Eine Melodie allein sagt wenig über ihre Akkorde: c d e f ergab erst Dm7.
     Gesucht wird darum der beste Weg über alle Schläge. Die drei
     Hauptdreiklänge sind billiger als die anderen, und der Bass zählt nur,
     wenn mehrere Stimmen da sind.
   - Dieselben Töne sind C6 und Am7. Der Grundton im Bass entscheidet, und ein
     Dreiklang mit anderem Bass (Am/C) geht vor einem Vierklang mit Lücke.
   - Akkordsymbole stießen aneinander (F#m ist breiter als drei Zeichen einer
     Schätzung) und an die Ziffern der Klammern darüber. Auf beides kam erst
     ein Bild des Beispiels mit gefundenen Akkorden.
15. **gebaut**: mehrere Systeme auf einmal kopieren und einfügen, Gespieltes
   nach Zeit und Dauer vergleichen, ABC mit Makros (`m:`), eigenen Zeichen
   (`U:`) und dem Kopf einer Datei. Funde:
   - Ein System, das früher endet als das Stück, muss beim Kopieren als Pause
     mitkommen. Sonst bliebe beim Einfügen dort stehen, was die andere Hand
     vorher spielte.
   - Makros und eigene Zeichen sind beide Textersatz vor dem Lesen, aber in
     zwei Durchgängen: Was ein Makro schreibt, darf eigene Zeichen enthalten.
16. **gebaut**: ein Noteneditor (`examples/notensatz/editor.dh`) und was ihm
   fehlte: Haltebogen, Schreibweise, Silbe und Name einer Note setzen, einen
   Legatobogen wegnehmen, wo ein Schlag auf dem Blatt liegt, seine Tonart und
   wann er klingt. Funde:
   - Ein Vorzeichen an einer gewählten Note meint ihren Buchstaben. Über den
     MIDI-Ton gesetzt, wurde aus des ein c. Darum lassen sich Töne jetzt beim
     Namen setzen.
   - Eine andere Taktart ließ leere Takte als zerhackte Pausen zurück, und ein
     Wiederholungsstrich am Ende ging verloren.
   - `SCORE_UNDO` nach einem gescheiterten Befehl nimmt eine echte Änderung
     zurück: Der Befehl hat nichts geändert, also gibt es dafür keinen Schritt.
   - Ein Klick auf ein Untermenü liegt über dem Blatt und darf ihm nicht gelten.
17. **gebaut**: der Noteneditor verwaltet die Besetzung (dazunehmen, wegnehmen,
    umstellen, umbenennen, stumm und allein), nimmt Noten von einer
    MIDI-Tastatur (einzeln oder zum Metronom eingespielt), zieht Töne mit der
    Maus und schreibt Schlagzeug über die Buchstaben. Funde:
    - Beim Umstellen wandert nicht alles mit: Das Tempo gilt allen und bleibt
      oben, und die Tonart des Stücks ist immer die des obersten Systems.
    - Eine Pause von ungerader Länge verteilt der Satz auf die Zählzeiten,
      im Stück bleibt sie eine Pause.
    - Nach dem Einfügen stand in stillen Takten eine Kette kleiner Pausen. Ein
      Takt, in dem nichts klingt, ist wieder eine ganze Pause.
    - Ein Eingabefeld merkt sich, was es gezeigt hat. Verglichen mit dem Stück,
      hielt es ein Rückgängig für Getipptes und schrieb den alten Text zurück.
18. **gebaut**: Papier, Rand und Notengröße gehören zum Stück (`paper=`,
    `margin=`, `space=`, in MusicXML `<defaults>`), Vorschläge und die Angaben
    im Kopf lassen sich per Befehl setzen. Der Noteneditor zeigt Seiten, druckt,
    sichert Einzelstimmen und den Klang, kennt die übrigen Zeichen und öffnet
    die Auswahl als Notentext. Funde:
    - Das Modul setzt weiter in Notenlinien-Abständen und kennt keine
      Millimeter. Es merkt sich das Papier nur, das Programm rechnet um.
    - In der Seitenansicht liegen Ränder und Lücken zwischen den Seiten, die
      der Satz nicht kennt. Zeichnen und Klicken gehen durch dasselbe Paar
      (`tiefer`, `hinauf`), sonst trifft der Klick ab Seite 2 daneben.
    - Nicht alles braucht ein Fenster: Was selten vorkommt, schreibt man als
      Notentext. Ein Fehler darin lässt Fenster und Stück, wie sie waren.
    - Zwei Instrumente dürfen gleich heißen. Ihre Einzelstimmen überschrieben
      sich gegenseitig, unter Windows auch bei anderer Groß- und Kleinschreibung.
19. **gebaut**: Der Noteneditor bleibt bei langen Stücken flüssig, hilft beim
    Üben (langsamer, in einer Schleife, auf der MIDI-Tastatur mitspielen oder
    Schritt für Schritt) und im Alltag (Kontextmenü, zuletzt geöffnet,
    Wiederherstellen nach einem Absturz). Im Modul: `SCORE_NOTES`, und
    `SCORE_MATCH` nimmt auf Wunsch nur einige Systeme. Funde:
    - Gesetzt sind 600 Takte in 13 ms. Langsam war das Zeichnen: Es ging in jedem
      Bild über das ganze Stück und suchte jede Note in der Auswahl. Mit 400
      Takten, alles ausgewählt, brauchte ein Bild 197 ms, jetzt 3.
    - Wer alle Noten einzeln nach ihrem Beginn fragt, lässt jede Frage die Stimme
      von vorn durchzählen.
    - Spielen Sänger und Klavier denselben Ton, traf der Pianist die Note des
      Sängers, und seine eigene galt als ausgelassen.
    - An der Naht einer Schleife ist ein etwas zu früher Ton der erste der
      nächsten Runde, kein falscher am Ende.
20. **gebaut**: Was keine Note ist, lässt sich anfassen (Stärke, Gabel,
    Akkordsymbol, Text, Tempo, Taktstrich, Sprung, Titel): `SCORE_MARKS` und
    `SCORE_MARK_*` finden, ändern und verschieben es, im Noteneditor mit Klick,
    Entf, Eingabe, Pfeilen und Maus. `SCORE_TRANSFORM` formt eine Stelle um.
    Funde:
    - Ein Zeichen hat keinen eigenen Platz im Stück, es gehört zu einem Schlag
      oder Taktstrich. Es heißt darum nach Art, System und Stelle, und seine
      Nummer gilt nur für den Satz, der gerade steht.
    - Wer eine Gabel wegnimmt, nimmt ihr Ende mit, sonst bliebe ein `!end`
      ohne Anfang im Text. Endet sie an einer Stärke, bleibt die stehen.
    - Rückwärts gehört ein Haltebogen zur anderen Note: Er hängt immer an der
      ersten von beiden.
    - Die Taste, die einen Dialog schließt, sah im selben Bild auch das Blatt.
      ESC nahm so die Auswahl mit, die Eingabetaste öffnete den Dialog neu.
21. **gebaut**: Der Noteneditor spricht Englisch. Jeder Anzeigetext geht
    durch `tr$`/`trf$` (`examples/notensatz/sprache.dh`), die Tafel steht in
    `sprache_en.dh`; die Sprache ist die der Laufzeit, `DH_NOTEN_SPRACHE`
    wählt eine andere. Jede Fehlermeldung des Moduls hat eine englische
    Vorlage (201 fehlten), ein Rust-Test hält das fest. Funde:
    - Eine gefangene Meldung (`CATCH e`) bleibt deutsch, auch unter
      `DHRT_LANG=en`: Programme vergleichen sie. Für Menschen gibt es jetzt
      `ERROR_MESSAGE$(e)`, das sie in die Sprache der Laufzeit bringt.
    - Die Tafel ist Drachenhauch-Code (`en("…", "…")`), keine Datei daneben:
      so nehmen `--export` und die Kopien der Prüfungen sie mit, ohne dass
      jemand an sie denkt.
    - Ein deutscher Schlüssel stand für zwei Dinge: „Violine“ war ein
      Instrument und im Menü der Violinschlüssel. Die Menüpunkte heißen jetzt
      „Violinschlüssel“ usw.
    - Kürzel stehen so im Menü, wie sie übergeben werden; die gui versteht
      `Strg+` wie `Ctrl+`, der Editor schreibt sie englisch (`kuerzel$`).
    - Eine Meldung aus zwei Literalen („… Finger fuer “ + „einen Ton“) lässt
      sich nicht als Ganzes übersetzen; jetzt zwei ganze Sätze.
    - `dhrt test` stürzte an einer Zeile ab, deren sechstes Byte mitten in
      einem Umlaut lag (`en("Rückgängig", …)`), beim Suchen nach `IMPORT`.
22. **gebaut**: Die Wiedergabe atmet und mischt. Unter einer Fermate läuft
    die Zeit langsamer (`fermata=`, Vorgabe doppelt so lang, 1 = nicht),
    eine Zäsur verdoppelt die stumme Hälfte ihrer Note -- in
    `SCORE_TEMPOS`, `SCORE_SECONDS` und der MIDI-Datei. Jedes Instrument hat
    Lautstärke und Platz (`volume=`, `pan=`, `SCORE_PART_SET_VOLUME`,
    `SCORE_PART_SET_PAN`), über MusicXML (`<volume>`, `<pan>`) und MIDI
    (Regler 7 und 10). Der Noteneditor mischt im Feld Besetzung mit zwei
    Reglern, „Seite einrichten“ sagt, wie lange Fermaten halten. Funde:
    - Zwei Fermaten übereinander (in zwei Stimmen) halten nicht doppelt so
      lang wie eine: es gilt die stärkere Dehnung, nicht ihr Produkt.
    - Wer nur das Instrument mit eigener Lautstärke in die MIDI-Datei
      schreibt, verliert beim Lesen das Verhältnis: ohne Regler nimmt ein
      Leser die Vorgabe von General MIDI (100 von 127). Mischt eins,
      bekommen jetzt alle Regler 7; beim Lesen wird das lauteste 100.
    - Ein Regler, der sein Stück bei jeder Bewegung ändert, legte beim
      Ziehen Dutzende Schritte zum Zurücknehmen an und hielt das Abspielen
      an. Er gilt jetzt beim Loslassen und spielt weiter. Und nach Strg+Z
      darf er seinen alten Wert nicht gleich wieder setzen: er setzt nur,
      was jemand an ihm bewegt hat.
    - MusicXML kennt keine Länge der Fermate; sie steht wie die Strophen in
      `<miscellaneous-field>`.
    - `SCORE_LOAD(datei)` nimmt bei MusicXML nur den ersten Teil; wer eine
      Partitur im Rundweg prüft, lädt mit `-1`.
    Grenze: ABC schreibt weder Lautstärke noch Platz noch die Länge der
    Fermate. Den Platz eines geplanten Klangs fragt der Test des Editors
    mit `AUDIO_GET_PAN` (seit #682).
23. **gebaut**: Arrangieren. `SCORE_EXPLODE` verteilt die Akkorde der
    ersten Stimme eines Systems auf mehrere (oben ins erste, der Rest ins
    letzte), `SCORE_REDUCE` zieht Systeme als Akkorde in eines zusammen,
    `SCORE_PIANO_REDUCTION` macht aus der Partitur einen Klavierauszug auf
    zwei Systemen, geteilt an einem MIDI-Ton. Im Noteneditor stehen
    „Bearbeiten → Arrangieren“ für die Auswahl und „Datei → Klavierauszug“
    (ein neues Stück ohne Datei; vorher fragt er, ob das alte gesichert
    werden soll). Funde:
    - Ein Haltebogen beim Verteilen hält nur, wo dasselbe System danach
      denselben Ton bekommt; sonst bliebe ein Bogen ins Leere.
    - Zusammengezogene Abschnitte und Pausen dürfen nicht über den
      Taktstrich reichen: der Notentext schrieb eine Pause von drei Vierteln
      quer über ihn (`r/2.` ohne `|`), und das Lesen nahm sie an. Geteilt
      wird jetzt an jedem Taktanfang.
    - Wer die Quellen nach dem Zusammenziehen im Editor einzeln zu Pausen
      macht, bekommt eine Pause je alter Note (`r/4 r/4 r/2`). Ist das Ziel
      eines der Systeme, schweigen die anderen jetzt im Modul selbst, mit
      einer Pause je Takt.
    - Eine Länge, die kein Notenwert ist (5/16 zwischen einem punktierten
      Achtel und einer Halben), teilt der Notentext selbst in gebundene
      Werte; das Modul muss sie nicht vermeiden.
    - Eine Partitur mit `written=on` wird klingend bearbeitet und danach
      zurückgeschrieben; `umschreiben` versetzt intervalltreu, der Rundweg
      ändert keine Schreibweise.
    Grenzen: Triolen werden nicht zusammengezogen. Ein Ton, der über das
    Ende der Stelle hinausklingt, wird dort neu angeschlagen. Der
    Klavierauszug kennt eine Stimme je Hand.
24. **gebaut**: Satz prüfen. Jedes Instrument hat einen Umfang
    (`range=c4-a5`, `SCORE_PART_RANGE$`, `SCORE_PART_SET_RANGE`), ohne
    Angabe den üblichen seines GM-Klangs (Tafel in `pruefen.rs`),
    Schlagzeug keinen. `SCORE_CHECK` findet Töne außerhalb des Umfangs
    und Quint- und Oktavparallelen, sechs Zahlen je Befund. Im
    Noteneditor „Noten → Satz prüfen …“ mit einer Liste und „Hingehen“
    (wählt die Stelle, bei Parallelen beide Systeme), der Umfang steht im
    Feld Besetzung und gilt wie ein Name. Funde:
    - Eine Stimme, die eine andere in Oktaven verdoppelt, ist bei jedem
      Schritt eine Oktavparallele -- die Liste wäre voll davon. Laufen
      zwei Stimmen über mindestens vier Schritte mehr als zur Hälfte im
      selben Abstand, gelten sie als Verdopplung; kürzere Stellen bleiben
      Befunde.
    - Eine Stimme, die liegen bleibt, während die andere springt, macht
      keine Parallele: beide müssen sich bewegen. Ein Akkord oder eine
      Pause unterbricht die Linie.
    - Mit `written=on` zählt der Klang (Versatz des Instruments), sonst
      läge eine Klarinette um einen Ton daneben.
    - Vom weitesten Ton eines Akkords außerhalb wird einer gemeldet, nicht
      der erste; die Probe hatte zufällig den weitesten vorn.
    - Die Liste im Editor muss vor dem Prüfen geleert werden, sonst stehen
      bei „Nichts gefunden“ die alten Befunde darin.
    - Der Umfang heißt wie üblich `bb1-eb5`, nicht `a#1-d#5`; die Meldung
      beim Setzen ist ein eigenes Literal mit englischer Fassung.
    Grenzen: verdeckte Quinten und Oktaven und Parallelen innerhalb von
    Akkorden werden nicht gesucht. Die Tafel der Umfänge ist ungefähr.
    MusicXML und ABC behalten `range=` nicht.
25. **gebaut**: Begleitung schreiben. `SCORE_ACCOMPANY` macht aus den
    Akkordsymbolen Noten in der ersten Stimme eines Systems: gehalten,
    Bass und Akkord, Akkord auf jedem Schlag, gebrochen, Alberti, laufender
    Bass (`begleiten.rs`). Im Noteneditor „Bearbeiten → Begleitung
    schreiben“ für die Auswahl; hat das Stück keine Symbole, sucht der
    Editor sie vorher (`SCORE_FIND_CHORDS`, ein Strg+Z nimmt beides
    zurück). Funde:
    - Eine Lage je Akkord (wie `SCORE_CHORD_EVENTS`) springt; erst die
      Umkehrung, die sich am wenigsten bewegt, klingt wie gespielt.
    - Nach der Tonart geschrieben stünde in C-Dur unter `E` ein as; jetzt
      zählt die Schreibweise vom Grundton des Akkords, der Bass eines
      Schrägstrichs folgt dem Buchstaben im Symbol, die Annäherung im
      laufenden Bass dem Akkord, zu dem sie führt.
    - Der laufende Bass nahm den Zielton immer im selben Fenster und
      sprang dann eine Oktave (f3, g#2); er nimmt jetzt den nächsten, läuft
      hinab, wo er hoch liegt, und schlägt nie denselben Ton als
      Annäherung an.
    - Der Bass eines Schrägstrichs (`G7/B`) lag oben noch einmal; er liegt
      jetzt nur unten.
    - `beat` brauchte keine eigene Prüfung der Eins: der Takt beginnt jede
      gebrochene Art ohnehin neu (die Gegenprobe zeigte, dass die zweite
      Bedingung nie entschied).
    Grenzen: eine Stimme, sechs feste Muster; Akkorde, die innerhalb eines
    Achtels wechseln, werden nicht gebrochen.
26. **gebaut**: Suchen. `SCORE_FIND` findet ein Motiv als Notentext im
    ganzen Stück, genau, versetzt (gleiche Intervalle) oder im Rhythmus,
    fünf Zahlen je Fund (`suchen.rs`). Im Noteneditor „Bearbeiten →
    Suchen …“ (Strg+F), „Versetzt suchen …“ (Strg+Umschalt+F) und
    „Weitersuchen“ (F3), `examples/notensatz/suchen.dh`. Funde:
    - Das erste Suchen setzte die Auswahl zurück und sprang so immer zum
      ersten Fund; es sucht jetzt wie Weitersuchen nach der Auswahl.
    - Der Rhythmus zählt im Editor nur, wenn im Text Notenwerte stehen
      (`/`); sonst hätte die Vorgabe-Viertel jedes Motiv in Achteln
      verfehlt.
    - Die Gegenprobe „Rhythmus nie“ griff erst mit einem eigenen Fall, der
      nur am Rhythmus scheitert (`e4/4 f g/4` gegen `g/2`).
    - Ein Muster ist selten ein ganzer Takt: gelesen wird es mit
      `time=free`.
    - `linie` gab es schon (`pruefen.rs`); die Suche heißt `such_linie`.
    Grenzen: im Akkord nur der oberste Ton, eine Pause unterbricht, die
    Töne sind die geschriebenen; Schlagzeug bleibt aus; kein Ersetzen.
27. **gebaut**: Zweite Stimme. `SCORE_HARMONIZE` schreibt zur ersten
    Stimme eines Systems eine zweite in Stimme 2: Terzen oder Sexten in der
    Tonart, oder nach den Akkordsymbolen der Ton, der am besten passt (Terz,
    Sexte, dann Quarte oder Quinte), darunter oder mit `above` darüber
    (`zweistimmig.rs`). Im Noteneditor „Bearbeiten → Zweite Stimme“ für
    jedes gewählte System; fehlen Akkordsymbole, sucht der Editor sie
    vorher. Ein gebundener Ton behält seinen Partner über einen
    Akkordwechsel (sonst bände der Bogen zwei verschiedene Töne); wo die
    Melodie schweigt, füllt die zweite Stimme unsichtbar (`s`). Funde:
    - Ein Ton unter c0 fiel erst beim Wiedereinlesen auf („unerwartet
      '/1'“); er ist jetzt eine eigene Meldung mit dem Namen des Tons.
    - Drei Stellen waren überflüssig, Gegenproben und Nachdenken zeigten
      es: der Bass eines Schrägstrichs steht schon in den Tönen des
      Griffs, das Zurücksetzen des letzten Bogens erledigt `herausnehmen`,
      und im Editor kann ein zweiter Fehler im CATCH ohnehin nicht noch
      einmal gefangen werden.
    - Die Probe „nicht klingend“ griff erst mit einer Klarinette nach
      Akkordsymbolen: geschrieben verglichen, passte unter d5 ein g statt
      fis; bei Terzen in der Tonart ist es geschrieben wie klingend gleich.
    Grenzen: die zweite Stimme steht immer in Stimme 2, auch darüber (die
    Hälse zeigen dann nach unten); feste Abstände, keine Gegenbewegung;
    `chords` schaut nur auf den Ton der Melodie, nicht auf die Linie.
