# Licht und Schatten in 2D: das Modul glow

Eine Fackel im Kerker, eine Taschenlampe, ein Scheinwerfer auf dem
Wachturm: `glow` rechnet Licht, das an Wänden endet und weiche Schatten
wirft, und sagt, **wie hell es an einem Punkt ist** -- die Frage jedes
Schleichspiels. `glow` ist ein [eigenes Modul](eigene-module.md): eine
Bibliothek, die `IMPORT "glow"` lädt, nicht Teil der Laufzeit. Licht für
3D-Modelle ist etwas anderes, das können die Befehle `LIGHT_*` in
[g3d](module-g3d.md).

## Holen

```bash
dhrt paket suche licht
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-glow/drachenhauch-modul-glow.zip --als glow
```

Das legt die Bibliothek für alle Systeme nach `pakete/glow/`. Selbst
bauen: `cargo build --release` in
[`rust/module/glow`](../rust/module/glow/README.md) und die Bibliothek neben
das Programm legen.

## Eine Lampe, eine Wand

```basic
IMPORT "glow"
IMPORT "imgfx"
SCREEN(800, 600, "glow")
DIM g AS GLOW = GLOW_NEW(RGB(30, 34, 60))           ' Grundlicht: Nacht
GLOW_WALL_ADD_RECT(g, 380, 200, 40, 160)
GLOW_WALL_ADD_CIRCLE(g, 560, 180, 24)
DIM fackel AS INTEGER = GLOW_LIGHT_ADD(g, 200, 300, 320, RGB(255, 190, 110))

DIM karte AS IMAGE = IMAGE_NEW(202, 152)            ' ein Punkt je 4 Pixel
IMAGE_MIPMAPS(karte)                                ' weich vergrößern

WHILE NOT QUITREQUESTED()
    GLOW_LIGHT_SET_POS(g, fackel, MOUSE_X(), MOUSE_Y())
    CLS(RGB(150, 130, 110))                         ' die Szene, voll beleuchtet
    BOX(380, 200, 420, 360, RGB(110, 110, 125))
    CIRCLE(560, 180, 24, RGB(110, 110, 125))

    GLOW_RENDER(g, karte, -4, -4, 808, 608)         ' das Licht rechnen
    BLEND_MODE("multiply")
    DRAW_IMAGE(karte, -4, -4, 808, 608)             ' und darüberlegen
    BLEND_MODE("normal")
    TEXT(10, 10, "hell: " + FORMAT$(GLOW_LEVEL(g, 700, 300), "%.2f"), RGB(255, 255, 255))
    FLIP()
WEND
```

Koordinaten sind die des Programms (meist Pixel), y nach unten.

## Die Lichtkarte

`GLOW_RENDER(glow, image, x, y, w, h)` rechnet das Licht des Rechtecks
`x, y, w, h` in ein Bild. Mit `BLEND_MODE("multiply")` über die Szene
gelegt, lässt es von jeder Farbe so viel übrig, wie Licht da ist. Was
danach kommt (Anzeigen, Schrift, leuchtende Augen), bleibt unberührt.

* **Klein genügt.** Ein Punkt je 4 Pixel sieht gut aus und ist schnell:
  zehn Lampen mit 200 Pixeln Reichweite und achtzig Kisten brauchen auf
  einem Desktop-PC rund 3 ms. Doppelt so fein kostet das Vierfache.
* **`IMAGE_MIPMAPS` einmal rufen.** Sonst vergrößert die Grafik in
  Kästchen.
* **Einen Punkt Rand lassen** wie oben (`-4` bis `808`): beim weichen
  Vergrößern mischt sich der Rand des Bildes mit der Gegenseite.
* **Mit Kamera:** dem Rechteck dieselbe Stelle der Welt geben, die zu
  sehen ist, und das Bild dort zeichnen.

Mehr als volles Licht gibt es nicht. Wo sich Lampen überlagern, bleibt der
Farbton erhalten.

## Wände

Vieleck, Rechteck, Kreis oder Strecke. Wände dürfen sich überlappen. Jede
hat eine Nummer: `GLOW_WALL_SET_ACTIVE` öffnet eine Tür,
`GLOW_WALL_SET_POS` schiebt eine Kiste (die Stelle zählt wie beim Anlegen:
Ecke, Kreismitte, erster Punkt).

`GLOW_WALL_ADD_TILES` macht aus einer ganzen Kachelkarte eine Wand. Das
Feld zählt Zeile für Zeile, 0 ist frei, alles andere fest. Das ist
schneller als eine Kiste je Kachel.

**Wände leuchten ein Stück weit mit** (`depth`, Vorgabe 12), sonst sähe
man nicht, wogegen man läuft. Mit 0 bleiben sie dunkel, für dicke Mauern
von oben passt etwa die halbe Kachel.

## Lampen

| Was | Befehl |
|---|---|
| Reichweite, Farbe, Stärke | `GLOW_LIGHT_ADD` oder die `GLOW_LIGHT_SET_*`-Befehle |
| Flackern | je Bild eine andere Stärke (`GLOW_LIGHT_SET_INTENSITY`) |
| harte oder weiche Schatten | `size`: 0 ist hart, 4 die Vorgabe, 15 eine Fensterfront |
| Taschenlampe | `GLOW_LIGHT_SET_CONE` mit Richtung und Öffnung in Grad (0 = rechts, im Uhrzeigersinn) |

Die Nummern zählen ab 1 und werden nicht neu vergeben.

## Sehen und gesehen werden

* `GLOW_LEVEL` ist die Helligkeit an einem Punkt, 0 bis 1: der hellste der
  drei Farbkanäle. Es ist dasselbe Licht wie im Bild.
* `GLOW_LIGHT_REACHES` sagt, ob das Licht **einer** Lampe den Punkt trifft,
  etwa die Taschenlampe eines Wächters den Dieb.
* Eine Lampe mit Stärke 0 leuchtet nicht, aber `GLOW_LIGHT_REACHES` fragt
  sie trotzdem. So hat ein Wächter ein **Blickfeld**, und
  `GLOW_LIGHT_POLYGON` zeichnet es:

```basic
IMPORT "glow"
SCREEN(400, 300, "Blick")
DIM g AS GLOW = GLOW_NEW()
GLOW_WALL_ADD_RECT(g, 200, 100, 30, 60)
DIM blick AS INTEGER = GLOW_LIGHT_ADD(g, 60, 130, 300, intensity: 0)
GLOW_LIGHT_SET_CONE(g, blick, 0, 80)
IF GLOW_LIGHT_REACHES(g, blick, 150, 130) AND GLOW_LEVEL(g, 150, 130) > 0.4 THEN PRINT "Halt!"
POLYGON(GLOW_LIGHT_POLYGON(g, blick), RGBA(255, 80, 80, 60))
FLIP()
```

`GLOW_LEVELS` gibt die Helligkeit eines ganzen Rechtecks als Feld, etwa
einen Wert je Kachel für ein Rundenspiel -- auch ohne Fenster.

## Befehle

| Befehl | Was es tut |
|---|---|
| `GLOW_NEW(ambient = 0, depth = 12.0)` | eine neue Welt; `ambient` ist das Grundlicht (Farbe), `depth`, wie weit Licht in Wände dringt |
| `GLOW_FREE(glow)` | gibt die Welt frei |
| `GLOW_SET_AMBIENT(glow, color)` | das Grundlicht |
| `GLOW_SET_DEPTH(glow, depth)` | wie weit Licht in Wände dringt |
| `GLOW_WALL_ADD(glow, points)` | Wand als Vieleck `[x0, y0, x1, y1, …]`, liefert ihre Nummer |
| `GLOW_WALL_ADD_RECT(glow, x, y, w, h)` | Wand als Rechteck |
| `GLOW_WALL_ADD_CIRCLE(glow, x, y, r)` | Säule |
| `GLOW_WALL_ADD_LINE(glow, x1, y1, x2, y2)` | Wand ohne Dicke |
| `GLOW_WALL_ADD_TILES(glow, tiles, columns, tile_w, tile_h, x = 0.0, y = 0.0)` | eine Kachelkarte als eine Wand |
| `GLOW_WALL_REMOVE(glow, wall)` | nimmt eine Wand weg |
| `GLOW_WALL_SET_POS(glow, wall, x, y)` | verschiebt eine Wand |
| `GLOW_WALL_SET_ACTIVE(glow, wall, active)` | schaltet eine Wand ein oder aus (Tür) |
| `GLOW_WALL_ACTIVE(glow, wall)` | ist sie eingeschaltet? |
| `GLOW_WALL_COUNT(glow)` | wie viele Wände |
| `GLOW_LIGHT_ADD(glow, x, y, r, color = 16777215, intensity = 1.0, size = 4.0)` | eine Lampe mit Reichweite `r`, liefert ihre Nummer |
| `GLOW_LIGHT_REMOVE(glow, light)` | nimmt eine Lampe weg |
| `GLOW_LIGHT_SET_POS(glow, light, x, y)` | setzt sie an eine Stelle |
| `GLOW_LIGHT_SET_RADIUS(glow, light, r)` | ihre Reichweite |
| `GLOW_LIGHT_SET_COLOR(glow, light, color)` | ihre Farbe |
| `GLOW_LIGHT_SET_INTENSITY(glow, light, intensity)` | ihre Stärke, 1 ist voll |
| `GLOW_LIGHT_SET_SIZE(glow, light, size)` | ihre eigene Größe: je größer, desto weicher die Schatten |
| `GLOW_LIGHT_SET_CONE(glow, light, angle_deg, width_deg, soft_deg = 10.0)` | Lichtkegel mit weichem Rand; ab 360 Grad leuchtet sie wieder rundum |
| `GLOW_LIGHT_SET_ACTIVE(glow, light, active)` | schaltet sie ein oder aus |
| `GLOW_LIGHT_ACTIVE(glow, light)` | ist sie eingeschaltet? |
| `GLOW_LIGHT_COUNT(glow)` | wie viele Lampen |
| `GLOW_LIGHT_REACHES(glow, light, x, y)` | trifft ihr Licht den Punkt? |
| `GLOW_LIGHT_POLYGON(glow, light)` | was sie sieht, fertig für `POLYGON` |
| `GLOW_RENDER(glow, image, x, y, w, h)` | das Licht eines Rechtecks in ein Bild rechnen |
| `GLOW_LEVEL(glow, x, y)` | Helligkeit an einem Punkt, 0 bis 1 |
| `GLOW_LEVELS(glow, x, y, w, h, columns, rows)` | Helligkeit eines Rechtecks als Feld, Zeile für Zeile |
| `GLOW_COLOR(glow, x, y)` | Farbe des Lichts an einem Punkt |

## Grenzen

Licht geht geradeaus: Es wird nicht von Wänden zurückgeworfen, und Fenster
oder Wasser, die einen Teil durchlassen, gibt es noch nicht. Eine Wand ist
für alle Lampen eine Wand.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`GLOW_LIGHT_ADD: r muss eine Zahl > 0 sein, nicht 0`,
`GLOW_LIGHT_SET_POS: keine Lampe 12 in diesem GLOW`. Eine freigegebene Welt
meldet sich wie jedes Handle („das GLOW-Handle 0 wurde mit GLOW_FREE
freigegeben“).

Beispiel: [examples/nachtmuseum](../examples/nachtmuseum/LIESMICH.md). Der
Entwurf steht in [intern/entwurf-modul-glow.md](intern/entwurf-modul-glow.md).
