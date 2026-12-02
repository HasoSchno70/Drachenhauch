# Entwurf: Schnittstelle 3 der eigenen Module

Stand 2026-12-02. Nachfolger von [entwurf-module-2.md](entwurf-module-2.md).
Anlass: die drei Lücken, die das Modul `gtk` gezeigt hat
([entwurf-modul-gtk.md](entwurf-modul-gtk.md), „Was der Schnittstelle
fehlt“, Punkte 1 bis 3). Handbuch: [eigene-module.md](../eigene-module.md).

## Was fehlt

1. **Eine Funktion halten.** `rufen` (2b) nimmt nur ein Argument des
   laufenden Befehls. Ein `GTK_CONNECT(knopf, "clicked", FUNCTION ...)`
   müsste die Funktion aber bis zum Signal aufheben -- also über das Ende
   des Befehls hinaus.
2. **Die Nummer eines eigenen Handles.** `gib_handle` sagt dem Modul nicht,
   welche Nummer die Laufzeit vergibt; ein Rückruf oder Ereignis kann darum
   nicht „dieses Widget“ übergeben, nur ein Kennwort. Ebenso kann ein Befehl
   kein Handle zurückgeben, das es schon gibt, und nicht mehrere auf einmal
   anlegen.
3. **Verschachtelte Rückrufe** sind nicht festgelegt: ein Rückruf ruft einen
   Befehl desselben Moduls, der wieder ruft. Was gilt, und darf das Modul im
   inneren Befehl den `DhRuf` des äußeren benutzen?

## Was Schnittstelle 3 bringt

Neue Funktionen hinten in `DhApi` (`ABI` = 3; jede neue Funktion erhöht die
Nummer, entwurf-module-2.md):

| Funktion | Was |
|---|---|
| `funktion_halten(ruf, stelle) -> id` | hält die Funktion am Argument `stelle`; eine Nummer > 0, 0 = Fehler (gesetzt) |
| `rufen_gehalten(ruf, id, args, n, aus) -> i32` | ruft eine gehaltene Funktion; wie `rufen`, nur während eines Befehls des Moduls und in dessen Faden |
| `funktion_loslassen(id) -> i32` | lässt sie los; aus jedem Faden (aus einem fremden wird es vorgemerkt und beim nächsten Befehl erledigt) |
| `handle_anlegen(ruf, art, zeiger) -> nr` | ein neues Handle, ohne es zurückzugeben; die Nummer, -1 = Fehler |
| `gib_handle_nr(ruf, art, nr) -> i32` | ein bestehendes Handle zurückgeben (ungültig oder freigegeben ist ein Fehler) |
| `handle_suchen(ruf, art, zeiger) -> nr` | die Nummer zu einem Zeiger, -1 = keins (kein Fehler) |

Dazu eine Argumentart `HANDLE` (10) in `DhArg`: `ganz` = Nummer, `_frei` =
Art des Moduls. Ein Modul übergibt so ein Handle an `rufen` und
`rufen_gehalten`; im Programm kommt es als Handle seines Typs an
(`TYPEOF`, `IS`). Was das Modul **bekommt**, bleibt wie bisher eine Zahl
(`INTEGER`) -- sonst bräche ein Modul für 1 und 2, das ein Handle mit
`r.ganz` liest.

### Wer ruft Code?

Ein Befehl, der Drachenhauch-Code ruft, darf nicht in einen
Maschinencode-Bereich (er hielte Globale in Registern, der Rückruf sähe
alte Werte). Bisher stand das in der Signatur (`fn: FUNCREF`). Ein Befehl,
der eine **gehaltene** Funktion ruft, hat keinen solchen Parameter
(`GTK_ITERATE`, `COUNTER_ADD`). Er steht darum in einer eigenen,
freiwilligen Tafel `dh_modul_ruft_code` (Makro `ruft_code!`) -- ein
eigener Einstieg wie `dh_modul_doku`, damit `DhModul` seine Größe behält.

Die Laufzeit **erzwingt** die Angabe: `rufen_gehalten` und `rufen` in einem
Befehl, der weder in der Tafel steht noch einen FUNCREF-Parameter hat, sind
ein Fehler mit dem Namen des Befehls. Ein vergessener Eintrag fällt so beim
ersten Lauf auf, statt still falsche Globale zu zeigen. (Das schließt auch
eine Lücke von 2: ein Befehl mit einem Parameter ohne Typ konnte eine
Funktion bekommen und rufen, ohne als „ruft Code“ zu gelten.)

### Verschachtelt

Erlaubt und festgelegt:

- Ein Rückruf darf Befehle desselben Moduls rufen, auch den, der gerade
  ruft; jeder bekommt seinen eigenen `DhRuf`. Die Tiefe begrenzt der
  Aufrufstapel der VM wie bei jeder Rekursion.
- **Ein Modul benutzt immer den innersten `DhRuf`.** Den eines äußeren
  Befehls anzufassen, während ein innerer läuft, ist ein Fehler (gesetzt am
  inneren, die Funktion liefert ihren Fehlerwert). Die Laufzeit führt dafür
  einen Stapel der laufenden Aufrufe je Faden.
- Für Rückrufe aus fremdem C-Code (ein GTK-Signal mitten in
  `GTK_ITERATE`) hält die Crate den innersten Aufruf selbst bereit:
  `drachenhauch_modul::mit_ruf(|r| r.rufe_gehalten(f, &args))`.

### Loslassen

Gehaltene Funktionen leben im Faden des Programms (sie sind `Rc`). Ein
Modul lässt sie los, wenn es sie nicht mehr braucht -- typisch in `frei`
seiner Handle-Art oder im Freigabe-Rückruf der fremden Bibliothek. Eine
Nummer wird nie neu vergeben; eine unbekannte loslassen ist still (0).

## Was nicht dazukommt

Gezählte Handles, Modul ruft Modul, Laden ohne `IMPORT`, Bilder ohne Kopie
([entwurf-schlanke-runtime.md](entwurf-schlanke-runtime.md)) -- größere
Umbauten, eigene Aufgaben.

## Prüfung

- Rust-Tests in `nachgeladen::tests` (ein Modul im Prozess, ein Wirt, der
  verschachtelt ruft): halten, rufen, loslassen aus fremdem Faden,
  `ruft_code`-Pflicht, äußerer `DhRuf` im inneren Befehl, Handle anlegen,
  zurückgeben, suchen, als Argument.
- `jit::modul_tests`: ein Befehl aus der Tafel bleibt aus dem
  Maschinencode.
- `tests/pruef/werkzeugkette/eigene_module.dhtest`: das Beispiel `counter`
  (`COUNTER_WATCH`, `COUNTER_LAST`, `COUNTER_PAIR`) in einem Programm, das
  in einer Schleife mit Maschinencode Globale ändert.
- Der erste echte Nutzer: `gtk` und `gtk4` (`GTK_CONNECT` mit einer
  Funktion; Fälle in `modul_gtk.dhtest`/`modul_gtk4.dhtest` gegen echtes
  GTK). Dabei kam eine Regel dazu: hat ein Rückruf den Befehl schon
  scheitern lassen, ruft er nichts mehr (`nachgeladen::programm_rufen`) --
  GTK schickt nach einem Fehler weiter Signale.
