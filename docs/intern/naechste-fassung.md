# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Was hier steht, gehört
in den ersten Abschnitt „Was sich für bestehende Programme ändert“.

Was bis 2026.55 hier stand (die dritte Prüfrunde der Runtime), ist in
`docs/releases/release-2026.55.md` eingegangen; die volle Liste steht in der
Geschichte dieser Datei (git).

## Was sich für bestehende Programme ändert

- Nennt die `paket.json` eines Pakets `"dhrt": ">= 2026.60"`, holt eine
  ältere Laufzeit es nicht mehr, und `IMPORT` einer Datei aus dem Paket ist
  ein Fehler mit beiden Nummern. Ein Paket ohne `"dhrt"` geht wie bisher.
- `IMPORT "name"`, das weder eine Datei noch ein eingebautes Modul trifft,
  sucht jetzt auch eine Bibliothek `name.dll`/`libname.so`/`libname.dylib`
  (eigenes Modul), bevor es „Datei nicht gefunden“ meldet.
- `IMPORT "x"` nimmt nur eine Datei: ein Ordner `x` neben dem Programm
  brach bis 2026.55 mit „Zugriff verweigert“ ab, jetzt gilt das eingebaute
  bzw. eigene Modul.

## Neu

- **Paketverzeichnis:** `bibliotheken/verzeichnis.json`, die Seite
  `paketverzeichnis.html` der Website und `dhrt paket suche [wort ...]`
  (`--verzeichnis`, `DHRT_PAKETVERZEICHNIS`).
- **Mindestfassung:** `"dhrt": ">= 2026.60"` in der `paket.json` eines
  Pakets, geprüft von `dhrt paket hole` und `IMPORT`.
- **Eigene Module in Rust** ohne eigenen Bau: Crate
  `rust/drachenhauch_modul` (C-Schnittstelle `ABI` 1, Makros `befehl!`,
  `art!`, `modul!`), Beispiel `counter`; Befehle mit Signatur, Handles mit
  eigenem Typ und Grabsteinen, `.dhc` und `--export` nehmen die Bibliothek
  mit (`docs/eigene-module.md`).
- `dhrt modul neu <name>`: ein Modul-Projekt aus der Vorlage (Cargo,
  `paket.json`, Bau-Workflow); `dhrt modul plattform`. Der
  wiederverwendbare Workflow `.github/workflows/modul.yml` baut ein Modul
  für Windows, Linux x86_64/aarch64 und macOS; Pakete tragen die
  Bibliotheken in `<system>/`-Unterordnern.
- **Schnittstelle 2 für eigene Module** (`docs/intern/entwurf-module-2.md`):
  Ereignisse aus jedem Faden (`MODULE_EVENT_NEXT`, `MODULE_EVENT_KIND$`,
  `MODULE_EVENT_DATA$`, `MODULE_EVENT_COUNT`), Felder, MAPs und BUFFER
  hinüber und zurück, Rückrufe in das Programm während eines Befehls (nie im
  Maschinencode), Hilfe für Hover/F1/Vervollständigung und englische
  Meldungen (`doku!`), Bilder lesen und schreiben (RGBA-Kopie) und neue
  Bilder zurückgeben. Module für Schnittstelle 1 laden weiter.
- **Modul qr** (`rust/module/qr`): QR-Codes erzeugen, als PNG/SVG
  ausgeben und lesen; hängt als `drachenhauch-modul-qr.zip` am Release und
  steht im Paketverzeichnis.
