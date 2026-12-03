# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Was hier steht, gehört
in den ersten Abschnitt „Was sich für bestehende Programme ändert“.

Was bis 2026.57 hier stand, ist in die Notizen der jeweiligen Fassung
(`docs/releases/`) eingegangen; die volle Liste steht in der Geschichte dieser Datei (git).

## Was sich für bestehende Programme ändert

- Eigene Module: die Schnittstelle hat die Fassung 3. Module für 1 und 2
  laden weiter. Wer ein Modul gegen die neue Crate `drachenhauch_modul`
  neu baut und über `Wert` mit `match` ohne `_ =>` geht, ergänzt den Fall
  `Wert::Handle`. Ein Befehl mit einem Parameter ohne Typ, der darüber eine
  Funktion bekam und sie mit `rufe` rief, ist jetzt ein Fehler: der
  Parameter heißt `fn: FUNCREF`, oder der Befehl steht in `ruft_code!`.
- Module `gtk` und `gtk4`: sie brauchen Schnittstelle 3, also dhrt 2026.58
  (die Fassung hebt `"dhrt"` in ihren `paket.json` auf `>= 2026.58`). Ein
  Widget hat jetzt genau ein Handle: zweimal `GTK_BUILDER_GET` mit derselben
  id liefert dasselbe (`=` ist TRUE), und nach `GTK_FREE` ist auch das
  zweite freigegeben.

## Neu

- Eigene Module, Schnittstelle 3 (`docs/eigene-module.md`): eine Funktion
  des Programms halten und später rufen (`r.halte`, `r.rufe_gehalten`,
  `ruft_code!`, `mit_ruf`), Handles anlegen ohne Rückgabe, ein bestehendes
  zurückgeben, die Nummer zu einem Ding suchen, Handles an Rückrufe geben
  (`Wert::Handle`). Verschachtelte Rückrufe sind festgelegt. Beispiel
  `counter`: `COUNTER_WATCH`, `COUNTER_UNWATCH`, `COUNTER_PAIR`,
  `COUNTER_LAST`.
- `gtk`/`gtk4`: `GTK_CONNECT` und `GTK_TIMEOUT` (`GTK4_…`) nehmen statt des
  Kennworts auch eine Funktion. Das Signal ruft sie mit dem Widget, in
  beiden Schleifen und mitten in jedem Befehl, der es auslöst, sofort und
  auch verschachtelt; TRUE aus ihr ist die Antwort an GTK.
- `OPENDOC` öffnet auch einen Ordner (Explorer, Finder); ein Ordner, der ein
  Programm ist (`.app`), bleibt ein Fehler.

## Behoben

- IDE: „Plugin-Ordner öffnen“ beendete sie (`OPENDOC` nahm keine Ordner, und
  niemand fing den Fehler).
- IDE: nach dem Schließen eines Reiters beendete sie die nächste Prüfung einer
  Datei (Hinweise in ein freigegebenes Code-Feld). Betrifft 2026.57 und
  frühere.
