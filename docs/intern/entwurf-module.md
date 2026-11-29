# Entwurf: eigene Module in Rust ohne eigenen Bau

Stand 2026-11-29. Stufe 3 aus dem Plan in
[entwurf-pakete.md](entwurf-pakete.md#plan-naechste-stufen-2026-11-28).
Gebaut am selben Tag: `rust/drachenhauch_modul/` (die Schnittstelle),
`rust/drachenhauch_runtime/src/nachgeladen.rs` (die Laufzeit), Handbuch
[eigene-module.md](../eigene-module.md).

## Die Lücke

Ein Modul wie `json` oder `serial` gab es nur, wenn man dhrt neu baut:
Rust-Datei, Familie in `Vm::familie_rufen`, Eintrag in `builtin_index.json`,
Bau mit cmake und libclang. FFI (`DECLARE … LIB`) holt eine C-Funktion ohne
Bau, aber nur als nackten Aufruf: keine Signatur für den Compiler, keine
Handles mit Art, keine Meldungen im Wortlaut der Laufzeit, und jeder
Nutzer schreibt die `DECLARE`-Zeilen selbst.

## Ziel

```basic
IMPORT "counter"
DIM c AS COUNTER = COUNTER_NEW(10)
PRINT COUNTER_ADD(c, step: 5)      ' 15
COUNTER_FREE(c)
PRINT COUNTER_GET(c)               ' COUNTER_GET: das COUNTER-Handle 0 wurde mit COUNTER_FREE freigegeben
```

Die Befehle sollen sich anfühlen wie eingebaute: der Compiler prüft die
Argumentzahl, benannte Argumente gehen, `TYPEOF`, `IS` und `DIM … AS`
kennen den Typ, und ein Grabstein spricht wie jeder andere.

## Entscheidungen

### 1. Eine C-Schnittstelle, keine Rust-Schnittstelle

Rusts eigene ABI ist nicht stabil: ein Modul, das mit einer anderen
Compiler-Fassung gebaut ist als dhrt, könnte Strukturen anders anordnen.
Darum `#[repr(C)]` und `extern "C"` -- dann hält die Schnittstelle über
Compiler-Fassungen hinweg und lässt sich auch in C schreiben
(`rust/drachenhauch_modul/drachenhauch_modul.h`).

Für Rust gibt es die Crate `drachenhauch_modul`: dieselben Typen (die
Laufzeit benutzt sie selbst, eine Abweichung ist so ausgeschlossen) und
drei Makros (`befehl!`, `art!`, `modul!`) plus `Ruf` zum bequemen Lesen der
Argumente. Eine Panik im Modul fängt `befehl!` und macht einen Fehler
daraus; über die Grenze darf sie nicht.

### 2. Ein Einstieg, eine Tafel

Die Bibliothek hat genau eine Funktion `dh_modul_v1() -> *const DhModul`.
Darin: Fassung der Schnittstelle (`ABI` = 1), Name, Befehle (Name,
Signatur, Funktion) und Handle-Arten (Typname, Freigabe-Befehl,
Freigabe-Funktion). Ein späteres `dh_modul_v2` könnte neben v1 stehen --
eine Laufzeit lädt die Fassung, die sie kennt.

### 3. Werte gehen als kleine Struktur hinüber

`DhArg` trägt NIL, BOOLEAN, INTEGER, FLOAT oder STRING (Zeiger und Länge,
UTF-8, gültig für die Dauer des Aufrufs); alles andere kommt mit seinem
Typnamen, damit das Modul es benennen kann. Felder, MAPs und Objekte gehen
in Fassung 1 nicht hinüber -- wer sie braucht, nimmt Text (JSON). Zurück
geht ein Wert über `gib_*` der `DhApi`, die die Laufzeit mitgibt: das Modul
legt nie Speicher an, den die Laufzeit freigeben müsste.

### 4. Handles verwaltet die Laufzeit

Das Modul gibt einen Zeiger (`gib_handle(art, zeiger)`), die Laufzeit
vergibt die Nummer und taggt sie mit einer eigenen Art (`Value::Handle`,
Nummer hinter den eingebauten Arten). Zurück kommt der Zeiger nur über
`handle(stelle, art)`, das die Regel von `handle.rs` anwendet: eine Nummer,
die es nie gab, ist „ungültig“, eine freigegebene sagt, mit welchem Befehl.
`handle_frei` legt den Grabstein und ruft die Freigabe-Funktion des Moduls.
So spricht ein eigenes Modul dieselben Sätze wie `IMAGE_FREE` und
`DB_CLOSE`, ohne dass sein Autor sie kennt.

### 5. Geladen wird beim IMPORT, vor dem Übersetzen

Der Compiler braucht die Signaturen (Argumentzahl, Parameternamen,
Handle-Arten) und die Typen. Darum lädt der Präprozessor die Bibliothek,
sobald `IMPORT "name"` weder eine Datei noch ein eingebautes Modul trifft.
Gesucht wird `name.dll` / `libname.so` / `libname.dylib` (so legt `cargo
build` sie an): neben der Datei, in `pakete/name/` nach oben, in den
Bibliothekspfaden, neben der Laufzeit. Ein eingebautes Modul gewinnt immer.

Die Caches des Compilers aus `builtin_index.json` sind beim ersten Zugriff
eingefroren (`OnceLock`); statt sie aufzutauen, fragen die wenigen Stellen
das Register zusätzlich (`is_known_builtin`, `arity_von`,
`builtin_params_von`, `handle::befehl`, `handle::art`/`name`,
`typen_des_moduls`, `mit_signatur`). Solange kein Modul geladen ist, kostet
das eine atomare Abfrage.

### 6. Namen ohne Zusammenstoß

Jeder Befehl beginnt mit dem Modulnamen und `_` (`COUNTER_ADD`), kein Name
und kein Typ darf einen eingebauten treffen, ein Modul heißt nicht wie ein
eingebautes. Kommt später ein eingebautes Modul gleichen Namens dazu,
gewinnt es beim IMPORT -- das ist der Preis einer offenen Namensvergabe
ohne Verzeichnis; das Paketverzeichnis macht Namen sichtbar, bevor sie sich
stoßen.

### 7. Laufen: eine eigene Familie

Die Befehle laufen in der Familie 34 von `Vm::familie_rufen`, vor den
reinen. Sie sagt nur am Namen ab (Regel 6). Ein Modul ruft keinen
Drachenhauch-Code (es gibt keinen Weg dazu), darum darf ein Befehl in
einen Maschinencode-Bereich. Das Register ist eines je Prozess und wächst
nur.

### 8. .dhc und Export

Eine `.dhc` nennt ihre Module (`"nachgeladen": ["counter"]`), und
`model::load_program` lädt sie vor dem Lauf: neben der Laufzeit, im
Arbeitsordner, in dessen `pakete/`. `dhrt --export` legt die Bibliothek
neben die Exe. Ohne eigene Module bleibt die `.dhc` Byte für Byte, wie sie
war.

### 9. Nur mit `ffi`

Laden braucht `libloading`, das schon FFI braucht; ohne das Feature (der
Web-Bau) ist `IMPORT` eines eigenen Moduls ein klarer Fehler. Alle
Laufzeiten des Installers haben `ffi`.

## Was bewusst fehlt

Wie es weitergeht: [entwurf-module-2.md](entwurf-module-2.md).


- **Rückrufe in Drachenhauch-Code.** Sie bräuchten die Regeln von
  `jit::befehl_im_bereich` und `gerufenes_harmlos` an der Schnittstelle;
  Fassung 1 bleibt ohne.
- **Felder und MAPs als Argument.** Text (JSON) trägt sie.
- **Hover und Vervollständigung im Editor** für Befehle eines Moduls, das
  nicht importiert ist. `--check` und der Sprachserver laden es beim IMPORT
  wie der Lauf; die IDE-Hilfe (F1) kennt sie nicht.
- **Gebaute Bibliotheken für alle Systeme im Paket.** Ein Paket mit einem
  eigenen Modul bringt die Bibliotheken mit, die sein Autor gebaut hat;
  `dhrt paket hole` baut nichts (Entscheidung 5 des Paket-Entwurfs).

## Zusage

Die Schnittstelle 1 (`ABI` = 1, die Typen in `drachenhauch_modul`, der
Einstieg `dh_modul_v1`) fällt unter [stabilitaet.md](../stabilitaet.md): ein
Modul, das heute lädt, lädt mit jeder späteren Fassung. Was sich ändern
müsste, bekommt eine neue Fassung der Schnittstelle neben der alten.

## Tests

- `nachgeladen::tests::modul_im_prozess`: ein Modul ohne Bibliothek
  eintragen, rufen, Handles, Grabsteine, Typfehler, eigener Fehler.
- `tests/pruef/werkzeugkette/eigene_module.dhtest`: das Beispiel `counter`
  mit cargo bauen, importieren (neben dem Programm und aus `pakete/`),
  Argumentzahl beim Übersetzen, benannte Argumente, `DIM … AS COUNTER`,
  `TYPEOF`, Grabstein, `.dhc` und Export.
