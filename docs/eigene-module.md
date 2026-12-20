# Eigene Module in Rust

Ein eigenes Modul bringt Befehle, die sich wie eingebaute verhalten, ohne
dass man dhrt neu baut: eine dynamische Bibliothek, die `IMPORT "name"`
lädt. Der Compiler prüft ihre Argumente nach der Signatur, benannte
Argumente gehen, ihre Handles tragen einen eigenen Typ, und ein
freigegebenes Handle meldet sich mit demselben Satz wie jedes eingebaute.

Für eine einzelne C-Funktion reicht weiter `DECLARE … LIB`
([ffi.md](ffi.md)). Ein Modul lohnt sich, wenn eine Bibliothek Dinge
verwaltet (Verbindungen, Geräte, Dokumente) oder mehrere Programme sie
benutzen sollen.

## Ein Modul anfangen

```bash
dhrt modul neu wetter
```

legt den Ordner `wetter/` an: ein Cargo-Projekt mit zwei Beispielbefehlen
(`WETTER_ADD`, `WETTER_HELLO$`), eine `paket.json` mit der Fassung dieser
Laufzeit, eine `README.md` und den Workflow `.github/workflows/bauen.yml`,
der das Modul für alle Systeme baut (siehe unten). Die Schnittstelle kommt
als git-Abhängigkeit mit dem Tag dieser Fassung. Danach
`cargo build --release` in `wetter/`, die Bibliothek neben das Programm
legen, fertig.

## Ein Modul in zehn Minuten

```toml
# Cargo.toml
[package]
name = "counter"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
drachenhauch_modul = { git = "https://github.com/HasoSchno70/Drachenhauch", tag = "v2026.56" }
```

```rust
// src/lib.rs
use drachenhauch_modul::{art, befehl, modul, Fehler, Ruf};

struct Zaehler { wert: i64 }
const COUNTER: u32 = 0;   // die Stelle in arten: [...] unten

fn neu(r: &mut Ruf) -> Result<(), Fehler> {
    let start = r.ganz_oder(0, 0)?;
    r.gib_handle(COUNTER, Box::new(Zaehler { wert: start }));
    Ok(())
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let schritt = r.ganz_oder(1, 1)?;
    let z: &mut Zaehler = r.handle(0, COUNTER)?;
    z.wert = z.wert.checked_add(schritt).ok_or_else(|| r.fehler("der Zaehler laeuft ueber"))?;
    r.gib_ganz(z.wert);
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, COUNTER)?;
    Ok(())
}

modul!("counter",
    befehle: [
        befehl!("COUNTER_NEW", "COUNTER_NEW(start: INTEGER = 0) AS COUNTER", neu),
        befehl!("COUNTER_ADD", "COUNTER_ADD(counter: COUNTER, step: INTEGER = 1) AS INTEGER", add),
        befehl!("COUNTER_FREE", "COUNTER_FREE(counter: COUNTER)", free),
    ],
    arten: [art!("COUNTER", "COUNTER_FREE", Zaehler)]);
```

`cargo build --release` legt `counter.dll` (Windows), `libcounter.so`
(Linux) oder `libcounter.dylib` (macOS) nach `target/release/`. Neben das
Programm gelegt:

```basic
IMPORT "counter"
DIM c AS COUNTER = COUNTER_NEW(10)
PRINT COUNTER_ADD(c, step: 5)     ' 15
PRINT TYPEOF(c)                   ' COUNTER
COUNTER_FREE(c)
```

Das ganze Beispiel mit mehr Befehlen (FLOAT, Text, BOOLEAN) steht in
[`rust/drachenhauch_modul/examples/counter.rs`](../rust/drachenhauch_modul/examples/counter.rs).

## Regeln

| Was | Regel |
|---|---|
| Modulname | klein, wie im `IMPORT`; nicht der Name eines eingebauten Moduls (das gewinnt immer) |
| Befehle | groß, beginnen mit dem Modulnamen und `_` (`COUNTER_ADD`); ein Text-Befehl darf auf `$` enden; kein Name eines eingebauten Befehls |
| Signatur | wie im Befehlsverzeichnis: `NAME(a: TYP, b: TYP = vorgabe) AS TYP`; optionale Parameter mit `[...]` oder Vorgabe. Daraus prüft der Compiler die Argumentzahl und kennt die Namen für benannte Argumente |
| Handle-Arten | ein Typname in Großbuchstaben (`COUNTER`), der Befehl, der sie freigibt, und der Rust-Typ dahinter |
| Fehler | `r.fehler("...")` -- die Laufzeit setzt `NAME: ` davor; ein falscher Typ über `r.ganz(i)` & Co. heißt wie bei jedem Befehl `NAME: erwartet INTEGER (Arg 1), erhalten STRING` |
| Panik | wird zum Fehler `NAME: Panik im Modul: ...`, das Programm kann sie mit `TRY` fangen |

## Argumente und Ergebnis

| Lesen | Nimmt |
|---|---|
| `r.ganz(i)` / `r.ganz_oder(i, vorgabe)` | INTEGER |
| `r.zahl(i)` | INTEGER oder FLOAT |
| `r.schalter(i)` | BOOLEAN |
| `r.text(i)` | STRING |
| `r.handle::<T>(i, art)` | ein Handle dieser Art |
| `r.anzahl()` | wie viele Argumente kamen (fehlende optionale kommen nicht) |

Zurück geht ein Wert mit `r.gib_ganz`, `gib_zahl`, `gib_bool`, `gib_text`
oder `gib_handle(art, Box::new(ding))`; ohne `gib_*` liefert der Befehl
nichts. Felder und MAPs gehen ab Schnittstelle 2 hinüber, gemischte und
verschachtelte Werte, Tupel und Werte der Laufzeit (VEC2, Bilder) ab
Schnittstelle 4 (unten).

## Handles

`gib_handle` übergibt der Laufzeit das Ding; sie vergibt die Nummer und
merkt sich den Typ. `r.handle(i, art)` holt es zurück und meldet selbst,
was nicht passt: eine Nummer, die es nie gab („ungültiges COUNTER-Handle
7“), ein freigegebenes („das COUNTER-Handle 0 wurde mit COUNTER_FREE
freigegeben“) oder ein Handle eines anderen Typs. `r.handle_frei(i, art)`
gibt es frei (doppelt ist still) und ruft dabei `drop` des Rust-Typs.

## Schnittstelle 2: Ereignisse, Felder, Rückrufe, Hilfe, Bilder

Was ein Modul mit `modul!(..., abi: 2)` zusätzlich kann. Eine Laufzeit mit
Schnittstelle 2 lädt auch jedes Modul für 1; ein Modul für 2 lädt nicht in
einer älteren und sagt das mit beiden Nummern.

| Was | Im Modul | Im Programm |
|---|---|---|
| Ereignisse aus jedem Faden | `let m = r.melder("name")?;` dann `m.melden("tick", "1")` | `MODULE_EVENT_NEXT("name")`, `MODULE_EVENT_KIND$()`, `MODULE_EVENT_DATA$()`, `MODULE_EVENT_COUNT("name")` |
| Felder, MAPs, Bytes lesen | `r.feld(i)`, `r.map(i)`, `r.bytes(i)` (Werte als `Wert`) | ein `ARRAY`, eine `MAP`, ein `BUFFER` als Argument |
| Felder, MAPs, Bytes zurück | `r.gib_feld(typ::INTEGER, &werte)`, `r.gib_map(...)`, `r.gib_bytes(...)` | `DIM s AS ARRAY OF INTEGER = ...` |
| Rückrufe | `r.rufe(i, &[Wert::Ganz(5)])` -- die Signatur nennt den Parameter `fn: FUNCREF` | eine Funktion, ein Lambda oder eine gebundene Methode als Argument |
| Hilfe im Editor | `doku!(befehle: [("NAME", "deutsch", "english")], meldungen: [...])` | Hover, F1 und Vervollständigung kennen den Befehl |
| Englische Meldungen | `doku!(..., meldungen: [("deutsche Vorlage {}", "english {}")])` | unter `DHRT_LANG=en` englisch; im `CATCH` bleibt es deutsch wie jede Meldung, `ERROR_MESSAGE$(e)` zeigt es englisch |
| Bilder | `r.bild(i)` (RGBA-Kopie als `Bild`), `r.bild_setzen(i, &rgba)`, `r.gib_bild(&bild)` | ein `IMAGE` als Argument oder Ergebnis (`AS IMAGE`); ohne Grafik ein Fehler wie bei jedem Bildbefehl |

```basic
IMPORT "counter"
COUNTER_TICKER(5, ms: 10)
DIM fertig AS BOOLEAN = FALSE
WHILE NOT fertig
    IF MODULE_EVENT_NEXT("counter") THEN
        IF MODULE_EVENT_KIND$() = "fertig" THEN fertig = TRUE ELSE PRINT MODULE_EVENT_DATA$()
    ELSE
        SLEEP(10)
    END IF
WEND
DIM c AS COUNTER = COUNTER_NEW(20)
PRINT COUNTER_APPLY(c, FUNCTION(x) x * 2)
```

* **Ereignisse:** Die Warteschlange hält je Modul 10 000; läuft sie über,
  fällt das älteste weg, und `MODULE_EVENT_NEXT` liefert zuerst ein
  Ereignis `lost` mit der Zahl. Kein Drachenhauch-Code läuft im Faden des
  Moduls. Wartet das Programm in `FLIP` auf eine Eingabe
  (`WINDOW_WAIT_EVENTS`), weckt jedes Ereignis es -- es sieht das Ereignis
  im nächsten Bild, nicht erst nach der Frist. `m.wecken()` (eine Meldung
  mit leerer Art, ab dhrt 2026.57) weckt nur und legt nichts ab: für ein
  Modul, dessen Arbeit erst der nächste eigene Befehl im Faden des
  Programms abholt (die Module `gtk` und `gtk4` wecken so, wenn GLib
  etwas zu tun hat).
* **Rückrufe** gehen nur, während der eigene Befehl läuft, und in seinem
  Faden. Ein Befehl mit `FUNCREF`-Parameter läuft nie als Maschinencode --
  der Rückruf sieht die Globalen so, wie das Programm sie gerade hat. Ein
  Fehler in der Funktion kommt als Fehler des Befehls zurück.
* **Felder** zurück haben eine feste Elementart (`INTEGER`, `FLOAT`,
  `BOOLEAN`, `STRING`), wie jedes Feld in Drachenhauch.

Das Beispiel `counter` zeigt alles davon (`COUNTER_TICKER`, `COUNTER_SUM`,
`COUNTER_STEPS`, `COUNTER_INFO`, `COUNTER_KEYS$`, `COUNTER_REVERSE`,
`COUNTER_APPLY`, `COUNTER_CALL`, `COUNTER_INVERT`, `COUNTER_GRADIENT`).
Ein Bild wird als Kopie gelesen und geschrieben; nach dem Schreiben lädt
die Grafik es beim nächsten `FLIP` neu hoch. Der Entwurf steht in
[intern/entwurf-module-2.md](intern/entwurf-module-2.md).

## Schnittstelle 3: Funktionen halten, Handle-Nummern

Was ein Modul mit `modul!(..., abi: 3)` zusätzlich kann (ab dhrt 2026.58).
Eine Laufzeit mit 3 lädt auch Module für 1 und 2.

| Was | Im Modul | Im Programm |
|---|---|---|
| Eine Funktion halten | `let f = r.halte(i)?;` (Parameter `fn: FUNCREF`), später `f.loslassen()` | eine Funktion, ein Lambda oder eine gebundene Methode, etwa für einen Beobachter |
| Eine gehaltene Funktion rufen | `r.rufe_gehalten(f, &[Wert::Ganz(5)])` -- der Befehl steht in `ruft_code!` | die Funktion läuft während eines Befehls des Moduls |
| Aus fremdem Code rufen | `mit_ruf(\|r\| r.rufe_gehalten(f, &args))` -- der innerste laufende Befehl | ein Signal mitten in `GTK_ITERATE` |
| Ein Handle anlegen, ohne es zurückzugeben | `let nr = r.handle_anlegen(art, Box::new(ding))?;` | mehrere Handles aus einem Befehl (als Nummern im Feld) |
| Ein bestehendes Handle zurückgeben | `r.gib_handle_nr(art, nr)` | `DIM l AS COUNTER = COUNTER_LAST()` |
| Die Nummer zu einem Ding | `r.handle_suchen(art, zeiger)` (`None` = keins) | -- |
| Ein Handle an eine Funktion | `Wert::Handle(art, nr)` in `rufe`/`rufe_gehalten` | kommt als Handle seines Typs an (`TYPEOF`, `IS`) |

```basic
IMPORT "counter"
SUB zeigen(c AS COUNTER, stand AS INTEGER)
    PRINT TYPEOF(c); " steht auf "; stand
END SUB
DIM c AS COUNTER = COUNTER_NEW(0)
COUNTER_WATCH(c, zeigen)
COUNTER_ADD(c, step: 5)
COUNTER_UNWATCH(c)
```

* **Wer ruft, sagt es.** Ein Befehl, der Drachenhauch-Code ruft, läuft nie
  als Maschinencode (sonst sähe der Rückruf Globale, die der gerade in
  Registern hält). Einen Parameter `fn: FUNCREF` sieht die Laufzeit selbst;
  ein Befehl, der eine **gehaltene** Funktion ruft, hat oft keinen
  (`COUNTER_ADD`, `GTK_ITERATE`) und steht darum in `ruft_code!["COUNTER_ADD"]`.
  Ruft ein Befehl, der weder das eine noch das andere hat, ist das ein
  Fehler mit seinem Namen -- ein vergessener Eintrag fällt beim ersten Lauf
  auf.
* **Gehaltene Funktionen leben im Faden des Programms.** Rufen geht nur
  während eines Befehls des Moduls; loslassen geht aus jedem Faden (aus
  einem fremden wird es vorgemerkt und vor dem nächsten Befehl erledigt) --
  typisch in `Drop` des Dings hinter einem Handle. Doppelt loslassen ist
  still; eine Nummer wird nie neu vergeben.
* **Verschachtelt** ist erlaubt: ein Rückruf darf Befehle desselben Moduls
  rufen, auch den, der gerade ruft, und auch seinen eigenen Zähler
  freigeben. Jeder Befehl hat seinen eigenen Aufruf; das Modul benutzt
  **nur den innersten** -- den eines äußeren anzufassen, während ein innerer
  läuft, ist ein Fehler. Darum vor dem Rückruf alle Verweise auf eigene
  Dinge loslassen (Werte herauskopieren), der Rückruf kann sie verändern.
* Was das Modul **bekommt**, ist weiter eine Zahl (`INTEGER`) -- auch ein
  Handle. Nur was es an eine Funktion gibt, kann `Wert::Handle` sein.
* **Nach einem Fehler ruft der Befehl nichts mehr.** Ist ein Rückruf
  gescheitert, steht sein Fehler im Befehl; jedes weitere `rufe` oder
  `rufe_gehalten` desselben Befehls liefert `Err`, ohne zu rufen -- eine
  fremde Bibliothek, die weiter Signale schickt, überschreibt den ersten
  Fehler nicht.

Das Beispiel `counter` zeigt alles davon (`COUNTER_WATCH`,
`COUNTER_UNWATCH`, `COUNTER_PAIR`, `COUNTER_LAST`), im Ernst benutzen es
die Module `gtk` und `gtk4` (`GTK_CONNECT` mit einer Funktion). Der
Entwurf steht in [intern/entwurf-module-3.md](intern/entwurf-module-3.md).

## Schnittstelle 4: Befehle der Laufzeit, Werte jeder Art

Was ein Modul mit `modul!(..., abi: 4)` zusätzlich kann (ab der Fassung
2026.60). Eine Laufzeit mit 4 lädt auch Module für 1 bis 3. Damit
braucht ein Modul, das einen eingebauten Befehl oder eine neue Art Wert
braucht, keine neue Fassung der Laufzeit mehr.

| Was | Im Modul | Im Programm |
|---|---|---|
| Einen eingebauten Befehl rufen | `let v = r.laufzeit("VEC2_NEW", &[Wert::Zahl(1.0), Wert::Zahl(2.0)])?;` | -- der Befehl läuft, als hätte das Programm ihn gerufen |
| Ein Argument jeder Art lesen | `let w = r.wert(i)?;` -- einfache Werte direkt, alles andere als `Wert::Verweis` (`v.art()`: `ARRAY`, `MAP`, `TUPLE`, `VEC2`, `IMAGE` …) | ein Feld, eine MAP, ein Tupel, ein Objekt, ein VEC2 |
| Hineinsehen | `r.elemente(&w)?` (Feld, Tupel, Werte einer MAP), `r.eintraege(&w)?` (MAP mit Schlüsseln) | auch verschachtelt |
| Werte bauen | `r.feld_bauen(&[...])`, `r.map_bauen(&[("name".into(), w)])`, `r.tupel_bauen(&[...])` -- Elemente dürfen selbst Verweise sein | gemischt: `ARRAY OF ANY`, `MAP OF ANY` |
| Einen Wert zurückgeben | `r.gib(&w)` -- auch einen Verweis: das Programm bekommt den Wert unverändert | `DIM p AS VEC2 = COUNTER_VEC(c)`, `(n, feld, m) = COUNTER_REPORT(c)` |
| Einen Wert über den Befehl hinaus halten | `let g = r.halte_wert(&w)?;`, später `r.hole(&g)?`, `g.loslassen()` | -- |

```basic
IMPORT "counter"
IMPORT "vec2"
DIM c AS COUNTER = COUNTER_NEW(3)
DIM p AS VEC2 = COUNTER_VEC(c)          ' baut das Modul mit VEC2_NEW
PRINT p.x; " "; p.y                      ' 3 6
PRINT COUNTER_RUN("UPPER$", ["abc"])     ' ABC -- jeder eingebaute Befehl
DIM n AS INTEGER
DIM feld AS ARRAY OF ANY
DIM m AS MAP OF ANY
(n, feld, m) = COUNTER_REPORT(c)         ' Tupel aus Zahl, gemischtem Feld, MAP
PRINT feld[2]; " "; MAP_GET(m, "name")    ' drei zaehler
```

* **Verweise gelten für den Aufruf.** Jedes Argument und jeder gebaute
  Wert ist für das Modul ein Verweis, der mit dem Befehl endet. Wer einen
  Wert länger braucht, hält ihn (`halte_wert`) und lässt ihn los wie eine
  gehaltene Funktion -- auch aus fremdem Faden.
* **Wer ruft, sagt es -- auch hier.** Ruft das Modul über `laufzeit` einen
  Befehl, der Drachenhauch-Code ausführt (mit einer Funktion als Argument,
  `GUI_UPDATE`, `TIMER_UPDATE` oder einen Befehl eines Moduls aus
  `ruft_code!`), muss der eigene Befehl einen Parameter `AS FUNCREF` haben
  oder in `ruft_code!` stehen; sonst ist es ein Fehler mit seinem Namen.
* Einen Befehl, den es nicht gibt, meldet die Laufzeit mit dem
  ähnlichsten Namen (`COUNTER_RUN: das Modul ruft den Befehl ABZ, den es
  nicht gibt. Meintest du ABS?`); Fehler des Befehls kommen als Fehler des
  Moduls zurück (`r.laufzeit(...)?`).
* Ein `match` über `Wert` in einem eigenen Modul braucht einen Arm `_ =>`
  (oder `Wert::Verweis(_)`), sobald es die Crate mit Schnittstelle 4 nimmt.
* In C (`drachenhauch_modul.h`) heißen die Funktionen `befehl_rufen`,
  `gib_wert`, `wert_feld`, `wert_map`, `wert_tupel`, `wert_element`,
  `wert_schluessel`, `wert_halten` und `wert_holen`; der Verweis steht in
  `DhArg._frei`.

Das Beispiel `counter` zeigt alles davon (`COUNTER_RUN`, `COUNTER_VEC`,
`COUNTER_REPORT`, `COUNTER_LEAVES`, `COUNTER_KEEP`, `COUNTER_TAKE`).

## Wo die Bibliothek liegt

`IMPORT "counter"` sucht, wenn es weder eine Datei `counter` noch ein
eingebautes Modul gibt, in dieser Reihenfolge:

1. neben der importierenden Datei,
2. in `pakete/counter/` von dort nach oben (ein Paket, siehe
   [pakete.md](pakete.md)),
3. in den Bibliothekspfaden (`DHRT_PATH`, `~/.drachenhauch/bibliothek`),
   direkt oder in `counter/`,
4. neben der Laufzeit.

In jedem dieser Ordner zuerst im Unterordner für dieses System
(`windows-x86_64`, `linux-x86_64`, `linux-aarch64`, `macos-aarch64`), dann
direkt darin. So bringt ein Paket die Bibliotheken für alle Systeme mit;
`dhrt modul plattform` nennt den Unterordner des eigenen.

Was `IMPORT` von einem Ordner aus findet, zeigt `dhrt modul liste [ordner]`
(mit `--json` für Werkzeuge), in der IDE das Menü **Module**. `dhrt modul
ordner` nennt den Ordner im Benutzerordner: Ein Modul, das dort entpackt
liegt, findet jedes Programm.

Ein Ordner gleichen Namens neben dem Programm (das Cargo-Projekt
`counter/`) stört nicht: `IMPORT` nimmt nur Dateien.

`MODULE_AVAILABLE("counter")` sagt TRUE, wenn das Modul geladen ist oder
`IMPORT` es vom Ordner des Programms aus an diesen Orten fände -- ohne es
zu laden. So fragt ein Programm, das selbst ohne das Modul auskommt,
bevor es ein anderes startet, das es importiert (`WINDOW_OPEN`; 199 und
sein Fenster „gesetzt“).

`dhrt --check`, der Sprachserver und die IDE laden das Modul beim IMPORT
genauso. `dhrt --export` legt die Bibliothek neben die Exe, und eine
`.dhc` nennt ihre Module und lädt sie vor dem Lauf (neben der Laufzeit oder
im Arbeitsordner).

## Beilagen

Braucht ein Modul Dateien neben sich -- eine fremde Laufzeit wie GTK,
Daten, Lizenztexte --, nennt die `paket.json` sie unter `"beilagen"`:

```json
{
  "name": "gtk4",
  "dhrt": ">= 2026.56",
  "beilagen": ["gtk4", "LIZENZEN.txt"]
}
```

Die `paket.json` liegt neben der Bibliothek oder, wenn die Bibliothek im
Unterordner ihres Systems steckt, eine Stufe höher. Jede Beilage wird erst
neben der Bibliothek gesucht, dann neben der `paket.json`. `dhrt --export`
legt sie unter demselben Namen neben die Exe, wo auch die Bibliothek
landet; fehlt eine, ist das ein Hinweis (der Zielrechner muss sie dann
selbst haben). Eine Beilage ist ein Weg nach unten -- kein absoluter Pfad,
kein `..`. Wo das Modul sie zur Laufzeit sucht, entscheidet es selbst
(den eigenen Ordner liefern `GetModuleHandleExW` bzw. `dladdr`); damit
Entwicklung und Export gleich laufen, sucht es neben sich und, im
Unterordner seines Systems, eine Stufe höher.

## Als Paket für alle Systeme

`dhrt paket hole` baut nichts -- wer ein Modul anbietet, legt die
Bibliotheken bei. Das übernimmt der wiederverwendbare Workflow
[`.github/workflows/modul.yml`](../.github/workflows/modul.yml) dieses
Repositorys: er baut auf Windows, Linux (x86_64 und aarch64) und macOS und
packt ein ZIP mit `name/<system>/<bibliothek>`, `paket.json`, `README.md` und
den `.dh`-Dateien daneben (`IMPORT "name/datei.dh"`). Den Workflow, der ihn ruft und das ZIP an das Release eines
Tags hängt, legt `dhrt modul neu` schon an:

```bash
git tag v0.1.0
git push origin v0.1.0
```

Wer das Modul benutzt:

```bash
dhrt paket hole https://github.com/nutzer/wetter/releases/download/v0.1.0/wetter.zip
```

Ins [Verzeichnis der Pakete](pakete.md#das-verzeichnis-der-pakete) kommt es
mit einem Eintrag in `bibliotheken/verzeichnis.json`. Die Bibliotheken für
Linux laufen ab glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40); der
Workflow bricht ab, wenn eine mehr verlangt.

## Module veröffentlichen (ohne Fassung)

Die Module in `rust/module/` dieses Repositorys erscheinen einzeln, ohne
eine Fassung der Laufzeit. Ein Tag `modul-<name>-<n>` startet
[`.github/workflows/modul-release.yml`](../.github/workflows/modul-release.yml):
er baut das Modul für alle Systeme, prüft es und legt das ZIP an zwei
Releases -- `modul-<name>-<n>` (dieser Stand, für immer) und `modul-<name>`
(immer der neueste). Keines von beiden wird „Latest“; das bleibt die
Fassung der Laufzeit. Das Release einer Fassung trägt seit
2026.62 keine Module mehr -- bis dahin baute es jedes noch einmal mit.

```bash
git tag modul-hop-2
git push origin modul-hop-2
```

Die Adresse des neuesten Stands ändert sich nie; auf sie zeigen das
Verzeichnis der Pakete, dieses Handbuch und die `paket.json` der Beispiele:

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-hop/drachenhauch-modul-hop.zip --als hop
```

Das `--als hop` gehört dazu: ohne es hieße das Paket wie das ZIP, läge also in
`pakete/drachenhauch-modul-hop`, und `IMPORT "hop"` fände es nicht.

Braucht ein Modul mehr als seine Bibliothek, legt ein Skript `beilagen.sh`
neben seiner `Cargo.toml` das dazu: der Bau ruft es auf jedem System mit dem
Ordner, in dem die Bibliothek liegt (`rust/module/narrator` baut so sein
Sprechprogramm).

Braucht ein neuer Stand eine neuere Laufzeit (etwa Schnittstelle 4), sagt
es das Feld `"dhrt"` seiner `paket.json`; `dhrt paket hole` weist eine zu
alte Laufzeit mit dieser Fassung ab.

## Das Modul qr

Das erste echte Modul liegt in
[`rust/module/qr`](../rust/module/qr/README.md): QR-Codes erzeugen
(`QR_NEW`), abfragen (`QR_SIZE`, `QR_GET`), als PNG oder SVG ausgeben
(`QR_SAVE_PNG`, `QR_SVG$`) und aus Bildern lesen (`QR_READ$`). Das Release `modul-qr` trägt es als `drachenhauch-modul-qr.zip`; `dhrt paket suche
qr` nennt den Befehl, der es holt.

```basic
IMPORT "qr"
DIM q AS QR = QR_NEW("https://hasoschno70.github.io/Drachenhauch/")
QR_SAVE_PNG(q, "code.png", scale: 8)
PRINT QR_READ$("code.png")
```

## Das Modul gtk

[`rust/module/gtk`](../rust/module/gtk/README.md) bringt Fenster mit GTK 3:
Kisten, Raster und Reiter, die üblichen Widgets, Menüs mit Tastenkürzeln,
Meldungsdialog und die Dateiwahl des Systems, jede Eigenschaft von GTK
(`GTK_SET_PROPERTY`), Oberflächen aus Glade oder Cambalache
(`GTK_BUILDER`) und CSS, dazu Kopfleiste, Listen, Umschaltknöpfe mit
Sinnbildern und ein Textbereich mit Schreibmarke, Auswahl,
Auszeichnungen und Rückgängig. Signale tragen ein Kennwort: `GTK_MAIN` ruft für
jedes eine Funktion des Programms, `GTK_ITERATE` macht sie zu Ereignissen
für die eigene Schleife (auch neben `SCREEN`). Statt des Kennworts nimmt
`GTK_CONNECT` auch eine Funktion: das Signal ruft sie mit dem Widget, in
beiden Schleifen und mitten in jedem Befehl, der es auslöst. Das Modul lädt GTK erst beim
Start -- unter Linux hat das System es, unter macOS Homebrew, unter Windows
liegt es in einem Ordner neben dem Modul (`gtk3/bin`, die Beilage, die
`--export` mitnimmt) oder in `DHRT_GTK_PATH`. Beispiele: `examples/223_gtk_modul.dh`,
`examples/224_gtk_notizen.dh`; wofür sich GTK neben der eigenen gui lohnt,
steht im [Entwurf](intern/entwurf-modul-gtk.md).

```basic
IMPORT "gtk"
IF NOT GTK_INIT() THEN END
DIM f AS GTKWIDGET = GTK_WINDOW("Hallo", 320, 120)
DIM k AS GTKWIDGET = GTK_BUTTON("_Klick")
GTK_ADD(f, k)
GTK_CONNECT(k, "clicked", "knopf")
GTK_SHOW(f)
FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
    PRINT tag; " "; signal
    RETURN FALSE
END FUNCTION
GTK_MAIN(beiSignal)
```

## Das Modul gtk4

[`rust/module/gtk4`](../rust/module/gtk4/README.md) ist dasselbe für GTK 4:
die Befehle heißen wie in `gtk`, nur mit `GTK4_` davor, wo sich beide
gleich verhalten. Anders sind die Menüs (ein Modell mit Aktionen, die
Leiste gehört zu einem Fenster) und die Dialoge: sie warten nicht, die
Antwort kommt als Signal `response` und steht in `GTK4_RESULT$`; die Formen
mit `$` (`GTK4_MESSAGE$`, `GTK4_FILE_OPEN$`) warten, auf Wunsch mit Frist.
Oberflächen aus Cambalache laden mit ihren Signalen. Neben `SCREEN` stellt
das Modul den OpenGL-Kontext von raylib nach jedem GTK-Befehl wieder her.
Unter Linux heißt das Paket `libgtk-4-1` (die Dialoge brauchen GTK 4.10),
unter Windows nimmt das Modul den Ordner `bin` eines GTK-4-Baus von
gvsbuild (`gtk4/bin` neben dem Modul, die Beilage, oder `DHRT_GTK4_PATH`).
Beispiele:
`examples/225_gtk4_modul.dh`, `examples/226_gtk4_notizen.dh`; Messungen
und die Abwägung gegen GTK 3 im [Entwurf](intern/entwurf-modul-gtk4.md).

```basic
IMPORT "gtk4"
IF NOT GTK4_INIT() THEN END
DIM f AS GTK4WIDGET = GTK4_WINDOW("Hallo", 320, 120)
GTK4_MESSAGE(f, "Weiter?", "frage", "Ja|Nein")
FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
    IF tag = "frage" THEN PRINT GTK4_RESULT$("frage")
    RETURN FALSE
END FUNCTION
GTK4_SHOW(f)
GTK4_MAIN(beiSignal)
```

## Das Modul grid

Spielfelder für Strategie- und Brettspiele liegen in
[`rust/module/spielfeld`](../rust/module/spielfeld/README.md): Hex-,
Quadrat- und Dreiecksraster mit Koordinaten, Pixeln, Wegsuche,
Reichweite und Sichtfeld -- ein reines Rechenmodul ohne fremde Crates.
Das Handbuch dazu ist [Spielfelder: das Modul grid](modul-grid.md); das Release `modul-grid` trägt es als `drachenhauch-modul-grid.zip`.

## Das Modul mapgen

Karten erzeugen liegt in
[`rust/module/mapgen`](../rust/module/mapgen/README.md): Inseln,
Kontinente, Höhlen, Provinzen, Flüsse und Orte aus einem Keim, als Ebenen
in derselben Folge, die grid nimmt -- ebenfalls ein reines Rechenmodul.
Das Handbuch dazu ist [Karten erzeugen: das Modul mapgen](modul-mapgen.md);
das Release `modul-mapgen` trägt es als `drachenhauch-modul-mapgen.zip`.

## Das Modul wfc

Kachelsynthese liegt in
[`rust/module/wfc`](../rust/module/wfc/README.md): Karten aus Kacheln, die
zu ihren Nachbarn passen -- nach Kanten (Straßen, Flüsse, Mauern) oder
gelernt aus einem kleinen Beispiel, in derselben Folge wie grid und mapgen.
Das Handbuch dazu ist [Kachelsynthese: das Modul wfc](modul-wfc.md); das Release `modul-wfc` trägt es als `drachenhauch-modul-wfc.zip`.

## Das Modul story

Dialoge liegen in [`rust/module/story`](../rust/module/story/README.md):
Gespräche aus einer kleinen Textdatei mit Knoten, Antworten, Bedingungen,
Variablen und eigenen Befehlen, Ereignis für Ereignis an das Programm
(`STORY_NEXT`). Das Handbuch dazu ist
[Dialoge und Erzählung: das Modul story](modul-story.md); das Release `modul-story` trägt es als `drachenhauch-modul-story.zip`.

## Das Modul behavior

Verhaltensbäume liegen in
[`rust/module/behavior`](../rust/module/behavior/README.md): Regeln für
Wachen, Händler und Tiere aus einer kleinen Textdatei (Folgen, Auswahlen
nach Vorrang, Dekoratoren), Tick für Tick gerechnet; die Aktionen führt
das Programm aus (`BEHAVIOR_TICK`, `BEHAVIOR_ACTION$`). Das Handbuch dazu
ist [Verhaltensbäume: das Modul behavior](modul-behavior.md); das Release `modul-behavior` trägt es als `drachenhauch-modul-behavior.zip`.

## Das Modul score

Ein Notensatz in
[`rust/module/score`](../rust/module/score/README.md): ein Stück als
Notentext mit Akkorden, Triolen, Artikulation, Legatobögen (auch
ineinander), Vorschlagsnoten, Takt-, Tonart- und Schlüsselwechseln,
Wiederholungen, Segno, Coda und D.C./D.S. und bis zu 16 Systemen zu je
vier Stimmen, auch mit Balken, Bögen und Triolen über zwei Systeme, dazu
Crescendo-Gabeln, Akkordsymbole, Fingersatz, Triller, Arpeggio,
Oktavierung und Pedal, Auftakt, Tempowechsel und Texte, Tabulatur mit
Gitarrentechniken,
Griffbilder, Stichnoten, Generalbass, freie Takte und Vierteltöne
(`SCORE_NEW`, `SCORE_ADD`, `SCORE_SET_STAFF`, `SCORE_SET_VOICE`), aus
MusicXML, ABC und MIDI-Dateien (`SCORE_LOAD`) oder Ton für Ton (`SCORE_ADD_NOTE`,
`SCORE_ADD_CHORD`),
gesetzt nach den Regeln des Notenstichs (`SCORE_LAYOUT`) und zurück als
Zeichen der eingebauten Notenschrift, Linien und Dreiecke
(`SCORE_GLYPHS`, `SCORE_LINES`, `SCORE_SHAPES`, Wörter wie „D.C. al Fine“
in `SCORE_WORDS`), dazu die Ereignisse zum
Abspielen (`SCORE_EVENTS`; Fermaten halten an, jedes Instrument hat seine
Lautstärke und seinen Platz, `SCORE_PART_SET_VOLUME`, `SCORE_PART_SET_PAN`) und welche Note gerade klingt
(`SCORE_NOTES_PLAYING`, `SCORE_GLYPH_NOTES`); `SCORE_SAVE` schreibt MusicXML für MuseScore
und andere Programme, ABC, eine MIDI-Datei zum Hören oder ein SVG-Bild. Ein Editor fragt, welche Note an einer Stelle des
Satzes steht, und ändert ihre Töne, Zeichen und Bögen (`SCORE_NOTE_AT`,
`SCORE_NOTE_RECT`, `SCORE_NOTE_SET_PITCHES`, `SCORE_NOTE_SET_MARKS`,
`SCORE_ADD_SLUR`) oder was an einem Schlag steht, von der Tonart bis zum
Akkordsymbol (`SCORE_BEAT_SET_MARKS`), fasst jedes Zeichen dort an, wo es steht
(`SCORE_MARK_AT`, `SCORE_MARK_SET_TEXT`, `SCORE_MARK_MOVE`), fügt Noten ein und löscht sie (`SCORE_NOTE_INSERT`,
`SCORE_NOTE_DELETE`), auch ganze Takte (`SCORE_MEASURE_INSERT`,
`SCORE_MEASURE_DELETE`, `SCORE_MEASURE_COPY`), kopiert Ausschnitte
(`SCORE_COPY$`, `SCORE_PASTE`), formt sie um (`SCORE_TRANSFORM`: spiegeln, rückwärts,
andere Notenwerte), verteilt Akkorde auf mehrere Systeme und zieht Systeme
zusammen (`SCORE_EXPLODE`, `SCORE_REDUCE`), macht einen Klavierauszug
(`SCORE_PIANO_REDUCTION`), prüft den Satz auf Töne außerhalb des Umfangs
eines Instruments und auf Quint- und Oktavparallelen (`SCORE_CHECK`,
`SCORE_PART_SET_RANGE`), transponiert alles (`SCORE_TRANSPOSE`) und nimmt
Schritte zurück (`SCORE_UNDO`). Ein Programm zum Üben bekommt die Schläge des
Metronoms (`SCORE_CLICKS`) und welche Note ein gespielter Ton trifft (`SCORE_MATCH`), wie pünktlich und wie
lang (`SCORE_MATCH_OFFSETS`). Für einen Klick
sagt `SCORE_POINT`, welcher Schlag und welcher Ton dort liegen. Akkordsymbole
findet das Modul selbst (`SCORE_FIND_CHORDS`), lässt sie mitklingen
(`SCORE_CHORD_EVENTS`) und schreibt aus ihnen eine Begleitung in sechs Arten
(`SCORE_ACCOMPANY`). Eine zweite Stimme schreibt
`SCORE_HARMONIZE` in Terzen, Sexten oder nach den Akkorden. Ein Motiv
findet `SCORE_FIND` genau, versetzt oder im Rhythmus. Unter den Noten stehen auf Wunsch ihre Namen, unter
dem Lied weitere Strophen. Eine
Partitur hat mehrere Instrumente mit Namen, auf Wunsch in Gruppen
geklammert und ohne leere Systeme; `SCORE_PART_EXTRACT` macht aus
einem den Stimmauszug, für transponierende Instrumente so, wie der Spieler
liest; `SCORE_SET_WRITTEN` schreibt die ganze Partitur so, jedes Instrument
in seiner Tonart. Schlagzeug hat seinen eigenen Schlüssel (`SCORE_STAFF_CLEF$`). Titel, Komponist, Fußzeile und Liedtext stehen im Satz
(`SCORE_SET_INFO`, `SCORE_ADD_LYRICS`), `SCORE_LAYOUT` bricht auf Seiten
um, `SCORE_GLYPH_OUTLINE` liefert die Umrisse der Zeichen für ein PDF, und `SCORE_FROM_NOTES` schreibt gespielte Töne (von einem
Keyboard) als Noten: quantisiert, mit Triolen, Stimmen, Systemen, Tonart
und Schreibweise. Das Modul rechnet, das Programm zeichnet und
spielt -- wie, zeigt
[`examples/notensatz/main.dh`](../examples/notensatz/main.dh). Einen ganzen
Noteneditor mit Menü, Werkzeugleisten, Schreiben mit Maus, Tasten oder
einer MIDI-Tastatur, Mischen, Üben, Seitenansicht und Drucken enthält [`examples/notensatz/editor.dh`](../examples/notensatz/editor.dh);
er spricht die Sprache der Laufzeit, Deutsch oder Englisch
(`DH_NOTEN_SPRACHE=de` oder `en` wählt eine andere), und die Meldungen des
Moduls gibt es in beiden Sprachen (`ERROR_MESSAGE$`). Das Release `modul-score` trägt es als `drachenhauch-modul-score.zip` (`dhrt paket suche notensatz`); selbst bauen: `cargo build --release`
im Ordner des Moduls.

```basic
IMPORT "score"
DIM s AS SCORE = SCORE_NEW("time=3/4 key=G d5/4 g4/8 a b c5 | d5/4 g4 g |")
DIM hoehe AS FLOAT = SCORE_LAYOUT(s, 60)
DIM g AS ARRAY OF FLOAT = SCORE_GLYPHS(s)
```

## Das Modul nav

Navigation in freien 2D-Welten liegt in
[`rust/module/nav`](../rust/module/nav/README.md): ein Navigationsnetz aus
Umriss und Hindernissen (aufgeblasen um den Radius der Figuren), der
streng kürzeste Weg darauf (`NAV_PATH`), Sichtlinien gegen die echten
Umrisse und Figuren, die ihrem Weg folgen und einander ausweichen
(`NAV_AGENT_SET_TARGET`, `NAV_UPDATE`). Das Handbuch dazu ist
[Navigation in freien Welten: das Modul nav](modul-nav.md), das Beispiel
[`examples/gaststube`](../examples/gaststube/LIESMICH.md); das Release `modul-nav` trägt es als `drachenhauch-modul-nav.zip`.

## Das Modul glow

Licht und Schatten in 2D liegen in
[`rust/module/glow`](../rust/module/glow/README.md): Lampen und Wände im
Handle, daraus eine Lichtkarte als Bild (`GLOW_RENDER`), die das Programm
mit `BLEND_MODE("multiply")` über seine Szene legt, und die Helligkeit an
jedem Punkt (`GLOW_LEVEL`) -- ein Rechenmodul, das ein `IMAGE` beschreibt.
Das Handbuch dazu ist [Licht und Schatten in 2D: das Modul
glow](modul-glow.md), das Beispiel
[`examples/nachtmuseum`](../examples/nachtmuseum/LIESMICH.md); das Release `modul-glow` trägt es als `drachenhauch-modul-glow.zip`.

## Das Modul items

Gegenstände für Spiele liegen in
[`rust/module/items`](../rust/module/items/README.md): Inventar mit
Plätzen und Gewicht, Ausrüstung mit Bedingungen, Beutetafeln mit festem
Keim und Rezepte, alles aus einer Textdatei (`ITEMS_LOAD`, `ITEMS_MOVE`,
`ITEMS_ROLL`, `ITEMS_CRAFT`). Das Handbuch dazu ist
[Gegenstände: das Modul items](modul-items.md), das Beispiel
[`examples/kramladen`](../examples/kramladen/LIESMICH.md); das Release `modul-items` trägt es als `drachenhauch-modul-items.zip`.

## Das Modul hop

Jump-and-Run-Spiele liegen in
[`rust/module/hop`](../rust/module/hop/README.md): Schrägen, Flächen zum
Durchspringen, fahrende Plattformen, Leitern und Wasser, Figur und Level aus
einer Textdatei oder Tiled (`HOP_LEVEL_START`, `HOP_STEP`, `HOP_NEXT$`). Das
Handbuch dazu ist [Jump-and-Run-Spiele: das Modul hop](modul-hop.md), das
Beispiel [`examples/laternenwald`](../examples/laternenwald/LIESMICH.md);
das Release `modul-hop` trägt es als `drachenhauch-modul-hop.zip`.

## Das Modul grammar

Eine Grammatikprüfung für deutsche Texte liegt in
[`rust/module/grammar`](../rust/module/grammar/README.md): Artikel, Fälle,
Verben, Satzstellung und leicht Verwechseltes, mit Vorschlägen
(`GRAMMAR_CHECK`, `GRAMMAR_SUGGESTIONS`) -- ein Beispiel für ein Modul, das
seine Daten mitbringt, hier ein Wörterbuch von 0,9 MB in der Bibliothek. Das
Handbuch dazu ist [Grammatik prüfen: das Modul grammar](modul-grammar.md);
das Release `modul-grammar` trägt es als `drachenhauch-modul-grammar.zip`.

## Das Modul audioenc

Ton als MP3 und Opus schreibt
[`rust/module/audioenc`](../rust/module/audioenc/README.md): Stück für Stück
mit Angaben (`AUDIOENC_OPEN`, `AUDIOENC_WRITE`) oder eine WAV-Datei auf
einmal (`AUDIOENC_CONVERT`) -- ein Beispiel für ein Modul, das
C-Bibliotheken mitbaut (LAME mit `cc`, libopus mit cmake) und dessen
Lizenzdatei ins Paket gehört, weil LAME unter der LGPL steht. Das Handbuch
dazu ist [MP3 und Opus schreiben: das Modul audioenc](modul-audioenc.md); das
Release `modul-audioenc` trägt es als `drachenhauch-modul-audioenc.zip`.

## Das Modul narrator

Mit einer Stimme, die fast wie ein Mensch klingt, liest
[`rust/module/narrator`](../rust/module/narrator/README.md) vor: es ahmt eine
kurze Aufnahme nach (`NARRATOR_SET_VOICE`, `NARRATOR_SPEAK`,
`NARRATOR_TAKE`) -- ein Beispiel für ein Modul, das die schwere Arbeit einem
eigenen Programm überlässt. Das liegt als Beilage daneben, und stürzt es ab,
merkt das Programm des Nutzers davon nichts. Das Handbuch dazu ist
[Vorlesen fast wie ein Mensch: das Modul narrator](modul-narrator.md); das
Release `modul-narrator` trägt es als `drachenhauch-modul-narrator.zip`.

## Das Modul vault

Hinter einem Passwort verschlüsselt
[`rust/module/vault`](../rust/module/vault/README.md) Texte und Dateien
(`VAULT_NEW`, `VAULT_WRITE`, `VAULT_READ$`) -- ein Beispiel für ein Modul, das
geprüfte Crates einpackt und seinen Schlüssel beim Freigeben des Handles
überschreibt. Das Handbuch dazu ist [Verschlüsselte Dateien: das Modul
vault](modul-vault.md); das Release `modul-vault` trägt es als
`drachenhauch-modul-vault.zip`.

## Sicherheit

Ein Modul ist Maschinencode und darf alles, was ein Programm auf dem
Rechner darf, ohne die Grenzen, die ein Drachenhauch-Programm hat. Lade nur
Module, deren Quelle du kennst.

## Zusage

Die Schnittstelle hat eine eigene Fassung (`ABI` = 4; Module für 1 bis 3 laden weiter). Ein Modul, das heute
lädt, lädt mit jeder späteren Fassung von dhrt ([stabilitaet.md](stabilitaet.md)).
Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-module.md](intern/entwurf-module.md).
