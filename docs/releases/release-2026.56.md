# Drachenhauch 2026.56

*Die Notizen zu dieser Fassung. Sie ist die Fassung **der eigenen
Module**: Wer Drachenhauch erweitern will, braucht dafür keinen eigenen Bau
der Laufzeit mehr. Ein Modul in Rust (oder C) wird eine Bibliothek, die
`IMPORT` lädt; seine Befehle verhalten sich wie eingebaute. Dazu kommen ein
Verzeichnis der Pakete, eine Mindestfassung je Paket und das erste echte
Modul, `qr`. Die Entwürfe liegen in `docs/intern/entwurf-pakete.md`,
`docs/intern/entwurf-module.md` und `docs/intern/entwurf-module-2.md`.*

## Was sich für bestehende Programme ändert

* **Mindestfassung:** Nennt die `paket.json` eines Pakets
  `"dhrt": ">= 2026.60"`, holt eine ältere Laufzeit es nicht mehr, und
  `IMPORT` einer Datei aus dem Paket ist ein Fehler mit beiden Nummern. Ein
  Paket ohne `"dhrt"` geht wie bisher.
* **`IMPORT "name"`**, das weder eine Datei noch ein eingebautes Modul
  trifft, sucht jetzt auch eine Bibliothek `name.dll` / `libname.so` /
  `libname.dylib` (ein eigenes Modul), bevor es „Datei nicht gefunden“
  meldet.
* **`IMPORT "x"` nimmt nur eine Datei:** ein Ordner `x` neben dem Programm
  brach bis 2026.55 mit „Zugriff verweigert“ ab -- jetzt gilt das
  eingebaute bzw. eigene Modul.

## Neu in dieser Fassung

**Eigene Module in Rust** ([Handbuch](../eigene-module.md))

* Eine Bibliothek mit dem Einstieg `dh_modul_v1`, gebaut gegen die Crate
  `rust/drachenhauch_modul` (eine C-Schnittstelle, Fassung `ABI` 2, dazu ein
  Header für C). Die Befehle prüft der Compiler nach ihrer Signatur,
  benannte Argumente gehen, Handles tragen einen eigenen Typ (`DIM c AS
  COUNTER`, `TYPEOF`, `IS`) und melden sich nach dem Freigeben wie jedes
  eingebaute.
* `IMPORT "name"` findet sie neben dem Programm, in `pakete/name/` (je
  System im Unterordner `windows-x86_64`, `linux-x86_64`, `linux-aarch64`,
  `macos-aarch64`), in den Bibliothekspfaden und neben der Laufzeit. Eine
  `.dhc` nennt ihre Module, `dhrt --export` legt die Bibliothek neben die
  Exe.
* Schnittstelle 2: **Ereignisse** aus jedem Faden des Moduls
  (`MODULE_EVENT_NEXT`, `MODULE_EVENT_KIND$`, `MODULE_EVENT_DATA$`,
  `MODULE_EVENT_COUNT`), **Felder, MAPs und BUFFER** hinüber und zurück,
  **Rückrufe** in das Programm während eines Befehls (nie im
  Maschinencode), **Hilfe** für Hover, F1 und Vervollständigung samt
  englischen Meldungen, **Bilder** lesen und schreiben.
* `dhrt modul neu <name>` legt ein Modul-Projekt an: Cargo, `paket.json`,
  README und einen Workflow, der das Modul über
  `.github/workflows/modul.yml` für Windows, Linux (x86_64, aarch64) und
  macOS baut und an ein Release hängt. `dhrt modul plattform` nennt den
  Unterordner des eigenen Systems.
* Die Schnittstelle fällt unter die [Zusagen](../stabilitaet.md): ein
  Modul, das heute lädt, lädt mit jeder späteren Fassung.

**Das Modul qr** -- QR-Codes erzeugen (`QR_NEW`), abfragen (`QR_SIZE`,
`QR_GET`), als PNG oder SVG ausgeben (`QR_SAVE_PNG`, `QR_SVG$`) und aus
Bildern lesen (`QR_READ$`). Es hängt als `drachenhauch-modul-qr.zip` an
diesem Release:
`dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/v2026.56/drachenhauch-modul-qr.zip --als qr`.

**Pakete**

* **Paketverzeichnis:** `bibliotheken/verzeichnis.json`, auf der Website als
  [Paketverzeichnis](https://hasoschno70.github.io/Drachenhauch/de/paketverzeichnis.html),
  und `dhrt paket suche [wort ...]` (`--verzeichnis`,
  `DHRT_PAKETVERZEICHNIS`). Eingetragen wird per Pull Request oder in den
  Discussions.
* **Mindestfassung** `"dhrt": ">= …"` in der `paket.json` eines Pakets (siehe
  oben).

## Unter der Haube

**Zahlen.** 2947 Befehle (2943) in 57 Modulen,
237 Beispiele auf der obersten Ebene von `examples/`,
**6582 Fälle in 546 Prüfsammlungen** (6567 in
544) und 846 Rust-Testfunktionen (832).

* Ein Befehl eines Moduls, der Drachenhauch-Code ruft (ein `FUNCREF`-
  Parameter in der Signatur), kommt nie in einen Maschinencode-Bereich --
  der Rückruf sieht die Globalen so, wie das Programm sie hat.
* Die Caches des Befehlsverzeichnisses bleiben eingefroren; die wenigen
  Stellen, die es fragen (Argumentzahl, Parameter, Handle-Arten, Typen,
  Aufrufform, Hover), fragen das Register der Module mit.
* Die Punkte eines Bildes erreicht man an einer Stelle
  (`Graphics::image_punkte_zugriff`); die Leinwand (`IMAGE_FILL_RECT` & Co.)
  geht jetzt auch hindurch.

## Was offen bleibt

* Ein Paket mit einem eigenen Modul bringt gebaute Bibliotheken mit;
  `dhrt paket hole` baut nichts. Die Bibliotheken für Linux brauchen eine
  ähnlich neue glibc wie die Ubuntu-Läufer von GitHub.
* Das Paketverzeichnis kennt bisher die drei Bibliotheken dieses
  Repositorys und `qr`.
* Das macOS-Paket ist nicht notarisiert, der Windows-Installer nicht
  signiert (SmartScreen warnt beim Herunterladen).
