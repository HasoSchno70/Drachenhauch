# Entwurf: eine schlanke Laufzeit mit nachgeladenen Modulen

Stand 2026-11-30. Nur gemessen und bewertet, nichts umgebaut. Baut auf
[entwurf-module.md](entwurf-module.md) und
[entwurf-module-2.md](entwurf-module-2.md) auf (Schnittstelle 2, gebaut).

## Die Frage

Seit Fassung 2026.56 lädt dhrt eigene Module: eine Bibliothek mit
`dh_modul_v1`, gebaut gegen `rust/drachenhauch_modul`, geladen beim
`IMPORT` (`nachgeladen.rs`). Kann dhrt damit auf einen Kern mit dem
Grundwortschatz schrumpfen, während die eingebauten Module (`pdf`, `db`,
`xlsx` …) als eigene Bibliotheken nachgeladen werden?

Drei Dinge wären zu gewinnen:

1. **Größe** -- ein Programm, das kein PDF schreibt, trägt krilla nicht mit.
2. **Bau und CI** -- ein Modul baut und prüft sich, ohne dass die Laufzeit
   (raylib, cmake, libclang, vier bis zehn Minuten LTO) neu baut.
3. **Ordnung** -- was über die Schnittstelle geht, kann nicht mehr still an
   Interna der VM hängen.

## Gemessen: was die Exe ausmacht

Gebaut mit der Toolchain aus `rust/build_runtime.py` (release, LTO),
`CARGO_TARGET_DIR=C:/dhsl`, Windows x86_64, Stand `daf03f18`. „Voll“ sind
die Features des Release (`--hardware`). Jede Zeile lässt ein Feature
weg; der Anteil ist der Unterschied zur vollen Exe. Die Anteile addieren
sich nicht genau: was zwei Features teilen (rustls, rustybuzz, zip),
fällt erst weg, wenn beide fehlen.

| Bau | Größe | Anteil |
|---|---|---|
| voll | 47,48 MB | |
| ohne `pdf` (samt Schriften) | 39,72 MB | **7,75 MB** |
| ohne `pdf`, mit `schriften` | 45,16 MB | 2,32 MB (krilla) |
| -- also die eingebauten Schriften (DejaVu) | | 5,43 MB |
| ohne `jit` und `ffi` | 41,82 MB | **5,66 MB** |
| ohne `ffi` | 47,28 MB | 0,19 MB |
| ohne `db`, `pg`, `mysql` | 43,66 MB | **3,82 MB** |
| ohne `pg` | 46,11 MB | 1,37 MB |
| ohne `mysql` | 46,80 MB | 0,67 MB |
| ohne `physik` (rapier 2D und 3D) | 43,97 MB | **3,50 MB** |
| ohne `serial`, `usb`, `bt`, `wifi`, `midi` | 46,52 MB | 0,96 MB |
| ohne `bt` (btleplug, tokio) | 46,67 MB | 0,81 MB |
| ohne `video` | 46,95 MB | 0,53 MB |
| ohne `http` | 47,11 MB | 0,36 MB |
| ohne `dialogs` | 47,35 MB | 0,13 MB |
| ohne `smtp` | 47,36 MB | 0,12 MB |
| ohne `net` | -- | übersetzt nicht (siehe unten) |
| Kern: gar kein Feature | 11,61 MB | |

Zum Vergleich die kleinen Laufzeiten des Installers (`LAUFZEITEN`, Bau vom
2026-11-28): `dhrt-mini` (Kern, `jit`, `ffi`) 17,12 MB, `dhrt-konsole`
(dazu Datenbank und Netz) 23,13 MB, `dhrt-spiel` (Grafik, Dialoge, Physik,
Schriften, `jit`, `ffi`) 37,25 MB.

Daraus grob geschätzt:

| Teil | MB | Lässt sich auslagern? |
|---|---|---|
| Kern (VM, Compiler, Werkzeuge, eingebettete Daten) | 11,6 | nein |
| Maschinencode (Cranelift) und FFI | 5,7 | nein |
| Grafik, Ton, gui, Barrierefreiheit, Tray (raylib, Kira …) | ~11 | nein |
| pdf samt Schriften | 7,8 | ja (die Schriften braucht auch `LOADFONT("sans")`) |
| Datenbank (SQLite, PostgreSQL, MySQL) | 3,8 | ja |
| Physik | 3,5 | nur mit Verlust (siehe unten) |
| Netz (TLS-Stapel, MQTT, WebSocket …), http, smtp | ~2 | ja, aber der TLS-Stapel wird geteilt |
| Hardware, Video, Dialoge | 1,6 | ja (Dialoge nein) |

`cargo bloat --crates` über die volle Exe (Schätzung des Werkzeugs, nur
der Code-Abschnitt; von 45,3 MiB Datei sind 30,9 MiB Code, der Rest vor
allem Daten wie die Schriften und die eingebetteten Verzeichnisse):

| Crate | Code |
|---|---|
| `dhrt` selbst (VM, Compiler, gui, Grafik, alle Familien) | 9,5 MiB |
| std | 3,7 MiB |
| Cranelift (`cranelift_codegen`, `cranelift_assembler_x64`, `regalloc2`) | 3,5 MiB |
| ohne Crate-Namen (vermutlich der C-Code: raylib, SQLite …) | 1,3 MiB |
| rapier3d + parry3d, rapier2d + parry2d | 1,5 + 1,1 MiB |
| rustls, ring | 530 + 104 KiB |
| krilla, skrifa, read_fonts, subsetter, write_fonts | 1,4 MiB zusammen |
| xmrs, xmrsplayer (MOD/XM) | 0,6 MiB |
| tokio_postgres, postgres, mysql | 0,6 MiB |
| regex (automata, syntax, aho_corasick) | 0,6 MiB |
| spellbook (Rechtschreibung) | 278 KiB |

Der größte einzelne Posten ist der eigene Code -- und von ihm geht nur
der Teil hinaus, der in den Familien der Module steht (`vm_dienste.rs`,
`pdf.rs`, `db.rs` …).

**Das Ergebnis vorweg:** Von 47 MB ließen sich rund 17 MB auslagern, fast
alles davon in drei Brocken (pdf mit Schriften, Datenbank, Physik). Der
„Grundwortschatz“ selbst ist nicht klein: Kern und Maschinencode sind
schon 17 MB -- genau `dhrt-mini`, das es heute gibt. Ein Spiel bleibt mit
Grafik bei rund 28 MB, egal wie man schneidet.

**Nebenbefund:** `http` ohne `net` übersetzt nicht. `Vm::tls_ca` steht
unter `cfg(feature = "net")`, `http_anfrage` und `try_html_impl` in
`vm_dienste.rs` benutzen es unter `cfg(feature = "http")`. Keine der
heutigen Laufzeiten baut diese Mischung, darum fiel es nicht auf.
Behoben mit diesem Entwurf: das Feld steht jetzt unter
`any(feature = "net", feature = "http")`.

## Welche Module gingen hinaus

Geprüft je Modul: Woran hängt es außer seinen Argumenten? Die
Schnittstelle trägt einfache Werte, Text, Felder, MAPs, Bytes, Handles mit
eigener Art, Ereignisse aus jedem Faden, Rückrufe während eines Befehls
und Bilder als RGBA-Kopie. Sie trägt nicht: Zugriff auf den Zustand der
VM oder der Grafik, eigene Werttypen, Aufrufe zwischen Modulen.

**Gingen mit der heutigen Schnittstelle** -- eigener Zustand, Handles
in einem Vorrat der VM (`self.pdf_dok`, `self.db_conns` …), den genauso
gut die Laufzeit für ein Modul führen kann:

| Modul | Abhängigkeit | Gewinn | Was zu tun wäre |
|---|---|---|---|
| `pdf` | krilla, DejaVu | 7,8 MB (krilla 2,3, Schriften 5,4) | `PDF_IMAGE` liest ein Bild (`bild_lesen`), `PDF_PREVIEW` zeichnet heute über raylib (`Graphics::pdf_vorschau`) -- im Modul rastert es selbst und gibt das Bild mit `gib_bild` zurück. `PDF_PRINT` (`drucken.rs`, GDI/lp) zieht mit. Die Schriften braucht auch `LOADFONT("sans")` (Feature `schriften`) -- sie blieben im Kern oder gingen in ein eigenes Schriften-Modul. |
| `db` | SQLite, PostgreSQL, MySQL | 3,8 MB | `GUI_FORM_LOAD`/`GUI_FORM_SAVE` (`vm_gui.rs`) rufen die Verbindung direkt -- der Kern müsste das Modul über `nachgeladen::rufen` fragen. Aufträge im Hintergrund (`hintergrund.rs`) werden eigene Fäden im Modul. |
| `xlsx` | (nur zip, xml) | klein | ohne Hindernis |
| `smtp`, `mqtt`, `websocket`, `osc`, `mdns`, `httpd` | rustls, webpki-roots | je klein | `NET_SET_TLS_CA` gilt heute für alle zugleich (`Vm::tls_ca`) -- ein gemeinsames Netz-Modul oder eine Einstellung je Modul. |
| `html`/`cloud` | ureq | 0,4 MB | `dhrt paket hole` lädt selbst über `html::http_download` -- der Kern behielte einen HTTP-Weg. |
| `serial`, `usb`, `bt`, `wifi`, `midi`, `firmata`, `modbus` | serialport, hidapi, btleplug+tokio, midir | 1,0 MB zusammen | `firmata` und `modbus` (RTU) benutzen `serial` -- ein Modul „geraete“ statt sieben, sonst rufen Module einander. |
| `video` | openh264, mp4 | 0,5 MB | `VIDEO_IMAGE` jedes Bild als Kopie (`bild_schreiben`) -- bei 1080p 8 MB je Bild. |
| `webcam` | zune-jpeg | klein | wie `video`; das Feature hängt heute an `graphics`. |

**Gingen nur mit Verlust:**

- **`physics2d`/`physics3d`** (rapier, 3,5 MB). Die Welt ist heute ein
  Wert (`Value::Phys2d`, `Rc<RefCell<…>>`): sie verschwindet, wenn keine
  Variable sie mehr hält, und `=` vergleicht das Objekt. Ein Modul-Handle
  ist eine Nummer (`Value::Handle(art, n)`) und lebt bis `_FREE` -- ein
  Programm, das je Level eine neue Welt anlegt und nie freigibt, liefe
  voll. Dazu kommen viele Aufrufe je Bild (Körperlagen); siehe Tempo.
- **`json`, `xml`, `save`, `regex`, `zeit`, `geld`, `vec2`** und die
  Spielbausteine (`ecs`, `astar`, `tween`, `animfsm`, `particles`, `tiled`
  …): ebenfalls Werte (`Value::Json`, `Value::Geld`, `Value::Vec2` …),
  dazu klein und vom Kern selbst benutzt (`serde_json` für `.dhc`, LSP und
  Pakete, `regex` in LSP und Doku). Hinausnehmen spart nichts.

**Gehen nicht:**

- **`gui`, `ui`, `audio`, `g3d`/`m3d`, `imgfx`, `sprite`, `camera`,
  `input`, `controller`, `chart`, `scene`, Tray, Dialoge** -- sie leben im
  Zustand von raylib und Kira (`Graphics`, Bildfolge, Eingabe-Flanken,
  Leerlauf, Barrierefreiheit), und das Fenster gehört genau einem Prozess.
  Ein Modul bekommt nur eine Kopie eines Bildes, kein Fenster. Mit rund
  11 MB ist die Grafik zudem der größte Block -- und gerade der bleibt.
- **Maschinencode und FFI** (`jit`, `ffi`) -- sie sind Teil der VM
  (`jit::befehl_im_bereich`, Rahmen, Merkplätze); `ffi` lädt heute
  überhaupt erst die Module.
- **Was Compiler und Werkzeuge kennen müssen**: `typen::builtin_typ`,
  `namen.rs` (alte Namen), `umstieg.rs`, der Index für Hover und `--check`
  -- das bleibt Verzeichnis im Kern, auch wenn der Code draußen liegt.

## Was die Schnittstelle dafür nicht kann

Gefunden beim Durchgehen; jede Zeile ist eine Lücke, die vor dem ersten
ausgelagerten Standardmodul geschlossen sein müsste.

1. **Laden ohne `IMPORT`.** Ein Programm ruft `XLSX_NEW()` auch ohne
   `IMPORT "xlsx"` -- es gibt nur eine Warnung („Das Programm laeuft
   trotzdem“). Ein eigenes Modul lädt aber erst beim `IMPORT`. Die Laufzeit müsste ein Standardmodul selbst laden, sobald der
   Compiler einen seiner Befehle sieht -- die Zuordnung Befehl → Modul hat
   sie im Index (`compiler::modul_von_builtin`), die Zuordnung Modul →
   Feature in `bau::MODULE`.
2. **`IMPORT "pdf"` findet zuerst das eingebaute Modul** (Schritt 2 der
   Auflösung in `preprocess.rs`, vor Schritt 4, der Bibliothek). Für ein
   ausgelagertes müsste `MODULES` es kennen, ohne es nativ zu haben.
3. **Laden hängt an `ffi`** (`nachgeladen::laden` nur mit dem Feature,
   `ffi` zieht `jit` mit Cranelift). Ein Kern, der Module lädt, bräuchte
   nur `libloading` -- heute geht das nicht getrennt.
4. **Handles ohne Zählung.** Werte, die sich selbst freigeben, kann ein
   Modul nicht bringen (siehe Physik). Dafür bräuchte `Value::Handle` eine
   Referenzzählung und die Schnittstelle einen Aufruf beim letzten
   Loslassen -- ein Umbau im Herz der VM.
5. **Kern ruft Modul, Modul ruft Modul.** `GUI_FORM_LOAD` braucht die
   Datenbank, `firmata` die serielle Leitung, `dhrt paket` HTTP. Rust kann
   `nachgeladen::rufen` schon heute aufrufen; ein Modul ein anderes nicht.
6. **Bilder ohne Kopie.** Für Video und Webcam je Bild eine volle Kopie;
   ein geteilter Puffer bräuchte eine Regel, wann die Grafik ihn umbaut.
7. **Meldungen und Parameter-Zweitnamen.** Die englischen Vorlagen der
   Module stehen in `daten/meldungen.en.txt` und zögen in deren `doku!`;
   Zweitnamen wie `PDF_TEXT(angle:)` → `angle_deg` (`compiler.rs`) kennt
   die Schnittstelle nicht.
8. **Der Web-Bau hat keine Bibliotheken.** WASM lädt keine DLL -- was die
   Spielwiese braucht (`physik`, `schriften`), muss dort fest hinein.

## Was es kostet

### Größe insgesamt

Die Summe wächst. Jede Bibliothek bringt ihre eigene Rust-Standardbibliothek
und ihre eigenen Kopien gemeinsamer Crates mit; LTO räumt nur innerhalb
einer Datei auf.

- **Grundlast je Modul:** das Beispiel `counter` (siebzehn Befehle, keine
  Abhängigkeit außer der Schnittstelle) ist als release-Bibliothek ohne
  LTO 207 KB groß, `qr` (image, qrcode, rqrr; LTO, gestrippt) 913 KB.
- **Doppelte Crates:** rustls mit ring und webpki-roots steckt heute einmal
  in dhrt und wird von `net`, `smtp`, `http`, `pg` und `mysql` geteilt
  (darum kostet `smtp` allein nur 0,1 MB). Fünf Netz-Module wären fünf
  TLS-Stapel -- rustls und ring sind rund 630 KiB Code, dazu die
  Wurzelzertifikate. `zip`, `serde_json` und `regex` brauchen Kern und
  mehrere Module.
- Wer alles installiert, trägt darum MEHR als heute; nur wer ein
  einzelnes Programm verteilt, trägt weniger.

### Bau und CI

- Jedes Modul baut auf vier Systemen (`modul.yml`: Windows, Linux x86_64
  und aarch64, macOS) -- das gibt es schon, für `qr`. Zehn Standardmodule
  sind vierzig Jobs je Release, dafür baut keiner davon raylib.
- Die Prüfsammlungen eines Moduls brauchen dhrt UND das Modul derselben
  Fassung; die CI der Laufzeit müsste die Standardmodule mitbauen, sonst
  prüft sie `pdf` nicht mehr. Der Gewinn „Modul-CI ohne Laufzeit-CI“ gilt
  nur für Änderungen am Modul selbst -- und auch dann braucht der Test eine
  gebaute Laufzeit (aus dem letzten Release, wie bei `qr`).
- Eine Änderung an der Schnittstelle (eine neue Funktion in `DhApi`
  erhöht `ABI`, entwurf-module-2.md) zieht alle Standardmodule nach.

### Stabilitätszusage

[stabilitaet.md](../stabilitaet.md) sagt: kein Befehl verschwindet, und
ein Programm, das heute übersetzt, übersetzt morgen. Daraus folgt:

- `IMPORT "pdf"` und `PDF_NEW` OHNE `IMPORT` müssen weiter gehen -- das
  verlangt die Lücken 1 und 2. Liegt die Bibliothek nicht da (jemand
  kopiert nur `dhrt.exe`), ist das ein neuer Fehler, den es heute nicht
  gibt.
- `MODULE_AVAILABLE("pdf")` und `dhrt --version` („dabei:“) fragen heute
  den Bau (`bau.rs`); morgen auch, ob die Bibliothek daliegt.
- Exportierte Programme tragen ihre Laufzeit in sich und bleiben, wie sie
  sind. Neue Exporte legen die Bibliotheken daneben (Schritt 4a' in
  `main.rs` tut das für eigene Module schon). Aus einer Datei werden
  mehrere -- wer „eine Exe zum Verschicken“ erwartet, merkt das.
- Die `.dhc` nennt heute nur eigene Module (`"nachgeladen"`); sie müsste
  auch die ausgelagerten Standardmodule nennen. Das darf sie: `.dhc`
  gehört zu ihrer Fassung.
- Eine Laufzeit mit einem Standardmodul einer ANDEREN Fassung (Teil-Update,
  vermischte Ordner) muss abgewiesen werden -- `abi_passt` reicht dafür
  nicht, die Befehle des Moduls können sich innerhalb derselben `ABI`
  geändert haben. Standardmodule bräuchten die Fassung von dhrt als
  Mindest- UND Höchstfassung.

### Tempo

Gemessen in einer Schleife über zwei Millionen Runden, je Runde ein
Aufruf, die Zeit der leeren Schleife abgezogen (Bau `voll`, Modul
`counter` als release-Bibliothek, Mittel aus drei Läufen auf ruhiger
Maschine):

```basic
FOR i = 1 TO N
    s = s + COUNTER_GET(c)      ' bzw. PDF_PAGE_COUNT(p), ABS(i)
NEXT
```

| Aufruf | Maschinencode | nur VM (`DHRT_JIT=aus`) |
|---|---|---|
| `ABS(i)` (reiner Befehl) | ~0 ns | 30 ns |
| `PDF_PAGE_COUNT(p)` (Familie 14) | 138 ns | 46 ns |
| Lesebefehl des Beispielmoduls `counter` (Familie 34) | 183 ns | 123 ns |

Ein Modulbefehl kostet je Aufruf rund 45 bis 75 ns mehr als ein
eingebauter in seiner Familie. Im Weg liegen (`nachgeladen::rufen`): das
Register hinter einem `Mutex`, der Name je Aufruf klein geschrieben (eine
neue Zeichenkette), die Anzeige kopiert, die Argumente in ein neues Feld.
Für `PDF_TEXT` oder `DB_QUERY` ist das nichts; für eine Physik mit
tausend Körperabfragen je Bild sind es 0,075 ms von 16,7. Es ließe sich
drücken (den Befehl beim Übersetzen auflösen statt am Namen, das Register
ohne Sperre lesen), ist aber kein Hindernis.

Nebenbefund: Mit Maschinencode kostet ein Befehl einer Familie DREIMAL so
viel wie in der VM (138 gegen 46 ns), für eingebaute und Modulbefehle
gleich. Woran das liegt (Übergang aus dem Maschinencode, Aussteigen), ist
nicht untersucht.

### Hilfe und Werkzeuge

Hover, F1, Vervollständigung und `--check` lesen heute den eingebauten
Index (`builtin_index.json`, `builtin_prosa*.json`, zusammen knapp 1 MB in
der Exe). Ein Modul bringt seine Hilfe über `doku!` -- aber erst, wenn es
geladen ist. Für Standardmodule bliebe der Index im Kern das
Verzeichnis (dann kennt der Editor `PDF_NEW` auch ohne Bibliothek), und
`dhrt pruef` hielte Index und `doku!` gleich. Zwei Quellen für denselben
Text sind genau die Art Doppelung, die hier schon oft auseinanderlief.

### macOS

dhrt läuft dort mit Hardened Runtime (`installer/posix/dhrt.entitlements`
ohne `disable-library-validation`). Standardmodule, mit derselben
Kennung signiert, sollten laden; ob fremde Module (`qr` aus dem Paket) in
einer signierten Laufzeit laden, ist für eigene Module ohnehin offen und
gehört auf einem Mac geprüft.

## Empfehlung

**Kurz: nicht als Umbau der ganzen Laufzeit.** Der Grundwortschatz mit
Maschinencode ist 17 MB groß und steht schon als `dhrt-mini` bereit; ein
Spiel braucht dazu die Grafik, die nicht hinausgeht. Auslagern lohnt nur
für drei Brocken (pdf mit Schriften, Datenbank, Physik, zusammen 15 MB),
und die Physik nur mit geänderter Bedeutung. Wer alles installiert, trägt
danach mehr als heute. Der Gewinn liegt beim Verteilen einzelner
Programme und in einer CI, die nicht für jedes Modul raylib baut.

Darum in Stufen, jede für sich nützlich und jede ein Halt:

### Stufe 0: was ohne Schnittstelle geht (klein)

- `cargo check` für die Mischungen der `LAUFZEITEN` und „ohne je ein
  Feature“ in die CI -- dann fällt eine Mischung wie die des
  Nebenbefunds auf, bevor jemand sie baut.
- **Die Schriften als Dateien neben dhrt statt in der Exe** (5,4 MB in
  `voll` und `dhrt-spiel`). Daten brauchen keine Schnittstelle: `LOADFONT`
  und `pdf` lesen sie beim ersten Gebrauch, `--export` kopiert sie nur,
  wenn das Programm sie braucht. Das ist der größte Einzelgewinn und der
  billigste.
- Prüfen, ob eine vierte kleine Laufzeit sich lohnt („konsole“ mit `pdf`,
  etwa 31 MB statt 47 für ein Rechnungsprogramm ohne Fenster).

### Stufe 1: ein Standardmodul über die Schnittstelle, fest eingebaut

Ein Modul (Vorschlag: `db`, 3,8 MB, sauber abgegrenzt bis auf
`GUI_FORM_LOAD`/`_SAVE`) wird eine eigene Crate unter `rust/module/`,
geschrieben gegen `drachenhauch_modul`. dhrt bindet sie **statisch** ein
und trägt sie beim Start ins Register ein, so wie es
`nachgeladen::tests::modul_im_prozess` heute ohne Bibliothek tut. Für den
Nutzer ändert sich nichts, auch nicht im Web-Bau. Aber:

- Die Schnittstelle muss tragen, was ein echtes Standardmodul braucht --
  dabei schließen sich die Lücken 1, 2, 5 (Kern ruft Modul) und 7.
- Das Tempo wird an echten Befehlen gemessen, und der Weg über
  Familie 34 lässt sich vor Stufe 2 schneller machen.
- Dieselbe Crate lässt sich als Bibliothek bauen -- Stufe 2 ist dann
  ein Bauschalter, kein Umbau.

Erst wenn Stufe 1 ohne Verrenkungen durchgeht, ist die Frage dieses
Entwurfs wirklich beantwortet.

### Stufe 2: der Mittelweg -- Standardmodule als Bibliotheken neben dhrt

`pdf` und `db` (danach vielleicht Hardware) als Bibliotheken, die der
Installer neben `dhrt` legt. Für den Nutzer ändert sich nichts: die
Laufzeit lädt sie selbst, mit und ohne `IMPORT`. Dafür:

- Lücke 3: Laden ohne `ffi` (nur `libloading`).
- Standardmodule binden sich an GENAU ihre Fassung (Mindest- und
  Höchstfassung), sonst mischt ein Teil-Update alte Befehle in eine neue
  Laufzeit.
- `--export` legt die gebrauchten Bibliotheken neben die Exe; ein
  Programm mit PDF ohne Fenster wird `dhrt-mini` + pdf, rund 25 MB statt
  47.
- `MODULE_AVAILABLE`, `dhrt --version` und `bau.rs` fragen, ob die
  Bibliothek daliegt.
- Die Release-CI baut die Module über `modul.yml` (vier Systeme je
  Modul), die Prüfsammlungen laufen gegen Laufzeit und Module derselben
  Fassung. Eine Änderung an einem Modul braucht dann keinen Neubau der
  Laufzeit -- aber die Laufzeit-CI prüft die Module weiter mit.

### Nicht empfohlen

- **Physik** auslagern, solange Modul-Handles nicht zählen (Lücke 4):
  Welten, die sich bisher selbst freigaben, liefen voll.
- **Netz-Module einzeln**: je TLS-Stapel 0,6 MiB, der Gewinn je Modul ist
  kleiner als die Kopie.
- **gui, audio, Grafik, Maschinencode** -- sie sind die Laufzeit.
- Kleine Module (`xlsx`, `ini`, Spielbausteine): Aufwand ohne Gewinn.
