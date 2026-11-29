# Entwurf: die nächste Fassung der Modul-Schnittstelle

Stand 2026-11-29. Nachfolger von [entwurf-module.md](entwurf-module.md)
(Schnittstelle 1, gebaut).

**Gebaut am selben Tag:** 2a, 2b, 2c und 2d als Schnittstelle 2 (`ABI` = 2,
Handbuch [eigene-module.md](../eigene-module.md)). Beim Bauen wich ab:

- **Hilfe und Meldungen kommen über einen eigenen Einstieg**
  `dh_modul_doku` (Makro `doku!`), nicht als Feld hinten in `DhModul`. Ein
  Modul für 1 hat eine kleinere `DhModul`; schon eine Referenz über das Ende
  hinaus wäre in Rust undefiniert. Ein eigener, freiwilliger Einstieg
  braucht keine Größe zu kennen.
- **Ein Modul nennt die Fassung, die es braucht** (`modul!(..., abi: 2)`;
  ohne: 1), nicht die der Crate -- so lädt ein Modul ohne Neues weiter in
  einer Laufzeit mit 1. Die Helfer der Crate (`melder`, `feld`, `rufe` ...)
  fragen `api.abi` selbst und melden eine zu alte Laufzeit.
- **Ob ein Befehl Drachenhauch-Code ruft**, steht nicht in einer eigenen
  Tafel, sondern in seiner Signatur: ein Parameter `fn: FUNCREF`
  (`nachgeladen::ruft_code`). Das steht ohnehin da, und eine zweite Angabe
  könnte ihr widersprechen.
- Die Ereignisse heißen im Programm `MODULE_EVENT_NEXT`,
  `MODULE_EVENT_KIND$`, `MODULE_EVENT_DATA$`, `MODULE_EVENT_COUNT`; ein
  Überlauf meldet sich als Ereignis `lost` mit der Zahl.

- **2e Bilder** gingen danach doch noch hinein: lesen und schreiben als
  RGBA-Kopie (`bild_groesse`, `bild_lesen`, `bild_schreiben`), ein neues
  Bild zurück (`gib_bild`). Die Laufzeit gibt das über `nachgeladen::Wirt`
  weiter (umgesetzt von `Vm`, zusammen mit den Rückrufen), ohne Grafik ist
  es der Fehler jedes Bildbefehls („ohne grafik gebaut“). Eine Kopie statt
  eines Zeigers auf die Punkte: die Grafik darf ein Bild jederzeit umbauen
  (Format, Größe), und ein Modul kann keinen Zeiger behalten, der danach
  ins Leere zeigt.

**Gefunden beim Bauen:** ein Modul, gegen eine längere `DhApi` gebaut, rief
in einer Laufzeit mit derselben `abi`-Nummer, aber kürzerer Tafel einen
Zeiger hinter dem Ende auf -- Absturz. Darum: **jede neue Funktion in
`DhApi` erhöht `ABI`**, auch wenn sie nur hinten dazukommt. Innerhalb einer
Fassung von dhrt ist das gleichgültig (alles aus 2a bis 2e kommt zusammen
als 2), zwischen zwei Fassungen nicht.

## Wo Schnittstelle 1 aufhört

Schnittstelle 1 trägt Module, die rechnen und Dinge verwalten: Argumente
und Ergebnis sind einfache Werte, Handles verwaltet die Laufzeit (`qr`,
`counter`). Was nicht geht:

- **Ereignisse.** Ein Modul kann nichts melden, ohne gefragt zu werden --
  keine Signale einer Oberfläche (GTK), keine Nachrichten aus dem Netz,
  keine Zeitgeber. Das ist die größte Lücke; GTK geht darum heute über FFI
  (`examples/207_gtk.dh`), nicht als Modul.
- **Felder, MAPs, Bytes.** `QR_READ_ALL` (alle Codes eines Bildes) oder
  ein Bild als Bytes gehen nur als Text.
- **Hilfe im Editor.** Hover, F1 und Vervollständigung kennen die Befehle
  eines Moduls nicht; es gibt nur die Signatur.
- **Englische Meldungen.** Was ein Modul meldet, bleibt in seiner Sprache.
- **Bilder der Laufzeit.** Ein Modul kann nicht in ein `IMAGE` zeichnen
  oder eines lesen.

## Wie die Schnittstelle wächst

**Verträglich, nicht in Sprüngen.** Ein eigener Einstieg `dh_modul_v2`
hieße: jedes Modul neu bauen, und jede Laufzeit trägt beide Wege. Stattdessen:

1. **`DhApi` wächst nur hinten.** Neue Funktionen kommen ans Ende der
   Struktur; was schon darin steht, bleibt an seiner Stelle. `DhApi::abi`
   nennt die Fassung der Laufzeit. Ein Modul, das eine neue Funktion braucht,
   fragt `api.abi >= 2` und meldet sonst einen klaren Fehler.
2. **`DhModul` wächst nur hinten**, und die Laufzeit liest ein neues Feld
   nur, wenn `DhModul::abi` es hat. Die Tafeln `DhBefehl` und `DhArt` bleiben,
   wie sie sind (ein neues Feld darin verschöbe jeden Eintrag eines Felds);
   Neues zu einem Befehl kommt als eigene Tafel, die über den Namen
   zugeordnet wird.
3. **Die Laufzeit lädt jedes Modul, dessen `abi` nicht größer ist als
   ihre** (`nachgeladen::abi_passt`). Ein Modul für 1 läuft in einer
   Laufzeit mit 2; ein Modul für 2 in einer mit 1 meldet beide Nummern. Das
   gilt schon ab der Fassung, die Schnittstelle 1 ausliefert -- sonst wäre
   „genau 1“ zugesagt.
4. **Ein echter Bruch** (eine Änderung, die alte Module nicht tragen) bekäme
   `dh_modul_v2` neben `dh_modul_v1`. Er ist nicht geplant.

## Was Fassung 2 bringen soll

In dieser Reihenfolge; jede Stufe ist für sich nützlich.

### 2a. Ereignisse über eine Warteschlange

Das Modul legt ein Ereignis ab, aus jedem Faden:
`api.melden(modul, art, daten)` -- `art` ein kurzer Text (`"klick"`,
`"nachricht"`), `daten` Text. Das Programm holt sie in seiner Schleife:

```
WHILE NOT QUITREQUESTED()
    DIM e AS STRING = MODULE_EVENT$("mqtt2")
    IF e <> "" THEN PRINT e
WEND
```

So läuft kein Drachenhauch-Code in einem fremden Faden und keiner mitten in
einem Modulbefehl -- die Regeln des Maschinencodes
(`jit::befehl_im_bereich`) bleiben unberührt. Für die meisten Fälle
(Netz, Geräte, Zeitgeber) reicht das; die Warteschlange ist begrenzt (eine
Meldung, wenn sie überläuft, wie bei `PROCESS_READ$`).

### 2b. Rückrufe

`api.rufen(ruf, stelle, args, n)` ruft eine FUNCREF, die als Argument kam,
im Faden des Programms und nur WÄHREND eines Modulbefehls (wie `SORT` mit
Vergleich). Das braucht:

- einen Vermerk je Befehl in einer neuen Tafel („ruft Drachenhauch-Code“),
  den `jit::befehl_im_bereich` und `gerufenes_harmlos` lesen -- solche
  Befehle laufen nie in einem Maschinencode-Bereich;
- Fehler im Rückruf kommen als Fehler des Befehls zurück (Datei und Zeile
  des Rückrufs in der Meldung);
- verschachtelte Aufrufe (ein Rückruf ruft wieder das Modul) sind erlaubt,
  die Sperre des Registers ist dabei nie gehalten (wie heute schon bei
  `frei`).

Damit ginge eine GTK-artige Bibliothek als Modul: `gtk_main` ruft die
Signale, solange der Befehl läuft.

### 2c. Felder, MAPs und Bytes

Neue Arten in `DhArg` (`FELD`, `MAP`, `BYTES`) mit Zugriff über die API
(`feld_laenge`, `feld_ganz(i)`, `feld_text(i)` ...) statt eines Abbilds im
Speicher -- die Laufzeit kann ihre Felder so umbauen, wie sie will. Zurück
über `gib_feld_beginnen(art, n)` / `gib_feld_ganz(x)` ... Bytes ohne Kopie
als Zeiger und Länge, gültig für den Aufruf.

### 2d. Hilfe und englische Meldungen

Eine Tafel `DhDoku` (Befehlsname, Kurzbeschreibung deutsch, englisch,
Beispiel). Der Sprachserver und die IDE (Hover, F1, Vervollständigung)
fragen das Register wie heute `builtin_prosa.json`; `dhrt doku` kann daraus
eine Seite für das Paket bauen. Meldungen: das Modul gibt eine Vorlage pro
Sprache (`api.fehler_vorlage("de-Text {}", "en text {}", ...)`), die
Laufzeit nimmt die Sprache, die sie spricht.

### 2e. Bilder der Laufzeit (später)

Lesen und Schreiben eines `IMAGE` als Pixelpuffer (RGBA, Breite, Höhe) --
die Grafik lädt danach neu hoch. Nur in Bauten mit Grafik; ein Modul fragt
`api.hat_grafik()`.

## Was bewusst draußen bleibt

- **Eigene Typen mit Werten** (wie `VEC2`): Handles reichen; ein Wert-Typ
  bräuchte Rechnen, Vergleichen, Ausgeben in der Laufzeit.
- **Eigene Schlüsselwörter oder Syntax.** Ein Modul bringt Befehle, keine
  Sprache.
- **Module, die Module laden.** Abhängigkeiten regelt `paket.json`.

## Tests, wenn gebaut wird

- `abi_passt` (schon da): älteres Modul lädt, neueres nicht.
- Je Stufe ein Rust-Test ohne Bibliothek (wie `modul_im_prozess`) und ein
  Fall in `eigene_module.dhtest` mit einem zweiten Beispielmodul.
- 2a: Ereignisse aus einem Faden, Überlauf. 2b: Rückruf mit Fehler, Rückruf
  im Maschinencode-Bereich wird abgelehnt (`DHRT_JIT` an und aus).
- Ein Modul für 1 (counter) läuft unverändert in der Laufzeit mit 2.
