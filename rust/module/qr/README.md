# qr -- QR codes for Drachenhauch / QR-Codes für Drachenhauch

A module of its own (native library), not part of the runtime: create QR
codes, draw them, save them as PNG or SVG, read them from images.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: QR-Codes erzeugen,
zeichnen, als PNG oder SVG speichern, aus Bildern lesen.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-qr/drachenhauch-modul-qr.zip --als qr
```

```basic
IMPORT "qr"
DIM q AS QR = QR_NEW("https://hasoschno70.github.io/Drachenhauch/")
QR_SAVE_PNG(q, "code.png", scale: 8)
PRINT QR_READ$("code.png")
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `QR_NEW(text, ecc = "M") AS QR` | a code for the text; error correction L, M, Q or H / ein Code für den Text; Fehlerkorrektur L, M, Q oder H |
| `QR_SIZE(qr)` | modules per side (21, 25, ...) / Module je Seite |
| `QR_GET(qr, x, y)` | is the module dark? outside is light / ist das Modul dunkel? außerhalb hell |
| `QR_SAVE_PNG(qr, path, scale = 8, border = 4)` | as PNG, `scale` pixels per module, `border` modules of margin / als PNG |
| `QR_SVG$(qr, scale = 8, border = 4)` | as SVG text / als SVG-Text |
| `QR_READ$(path)` | the first code in an image file (PNG, JPEG), "" if none / der erste Code in einer Bilddatei, "" wenn keiner |
| `QR_FREE(qr)` | free the handle / das Handle freigeben |

Drawing it yourself / selbst zeichnen:

```basic
DIM n AS INTEGER = QR_SIZE(q)
DIM x AS INTEGER
DIM y AS INTEGER
FOR y = 0 TO n - 1
    FOR x = 0 TO n - 1
        IF QR_GET(q, x, y) THEN BOX(10 + x * 4, 10 + y * 4, 13 + x * 4, 13 + y * 4, &H000000)
    NEXT
NEXT
```

Built by `.github/workflows/modul-release.yml` (tag `modul-qr-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs`, crates `qrcode`,
`rqrr` and `image`.
