# Entwurf: das Modul glow (Licht und Schatten in 2D)

Stand 2026-12-03. Ein eigenes Modul (`rust/module/glow`, wie nav, grid und
behavior), kein Teil der Laufzeit. Stufe 1 ist gebaut (Handbuch
[modul-glow.md](../modul-glow.md)); was der Bau gelehrt hat, steht am Ende.

## Wozu

Eine Fackel im Kerker, eine Taschenlampe, ein Wachturm mit Scheinwerfer:
Licht, das an Wänden endet und Schatten wirft. Dazu die Frage, die jedes
Schleichspiel stellt: *Wie hell ist es da, wo ich stehe?*

Was es schon gibt, reicht dafür nicht:

* `LIGHT_*` und `SHADOW_*` (g3d) beleuchten 3D-Modelle.
* `CIRCLE_GRADIENT` mit `BLEND_MODE("add")` malt einen Schein, der durch
  Wände geht.
* Das Sichtfeld von grid kennt Felder, nicht Pixel; `NAV_LINE_OF_SIGHT`
  beantwortet eine einzelne Sichtlinie.

## Name

`glow` (`GLOW_*`, Typ `GLOW`). `light` wäre naheliegend, aber `LIGHT_POINT`,
`LIGHT_AMBIENT`, `LIGHT_FREE` und andere gehören schon dem 3D-Licht, und ein
Modul darf keinen eingebauten Befehl nehmen.

## Wie das Licht ins Bild kommt

Ein Modul zeichnet nicht, darf aber ein `IMAGE` beschreiben (Schnittstelle
2). Darum rechnet glow eine **Lichtkarte**: ein kleines Bild, das sagt, wie
viel von jeder Farbe übrig bleibt. Das Programm legt es vergrößert und mit
`BLEND_MODE("multiply")` über die fertige Szene.

```basic
GLOW_RENDER(g, karte, 0, 0, 800, 600)
BLEND_MODE("multiply")
DRAW_IMAGE(karte, 0, 0, 800, 600)
BLEND_MODE("normal")
```

Ein Viertel der Auflösung genügt: Beim Vergrößern wird die Karte weich
gezogen, und weich ist Licht ohnehin. Die Alternative, je Lampe ein
Sichtvieleck mit Verlauf in ein Render-Ziel zu malen, brauchte im Programm
je Lampe mehrere Schritte und gäbe harte Schatten. Das Vieleck gibt es
trotzdem (`GLOW_LIGHT_POLYGON`), für Sichtkegel und eigene Effekte.

## Rechnen

**Je Lampe eine Schattentafel** statt eines Sweeps: Der Kreis um die Lampe
ist in 2048 Richtungen geteilt, jede merkt sich die Gerade der nächsten
Wand. Ein Punkt ist hell, wenn er vor dieser Geraden liegt. Wände dürfen
sich dabei beliebig überlappen und kreuzen, was der übliche Sweep nicht
verträgt. Die Richtungen zählen nach dem „Rautenwinkel“ (nur Division,
kein `atan2`), das ist schnell und überall gleich.

**Weiche Schatten:** Eine Lampe hat eine Größe. Gerechnet wird von mehreren
Punkten auf ihr; wer nur einen Teil davon sieht, liegt im Halbschatten.
Punkte, die von der Mitte aus hinter einer Wand lägen, rücken davor, sonst
leuchtete eine Lampe dicht an der Wand hindurch.

**Wände leuchten ein Stück weit mit.** Endete das Licht genau an der
Wandkante, wäre jede Wand schwarz, und man sähe nicht, wogegen man läuft.
Darum dringt es `depth` Einheiten ein und verliert sich dabei. Hinter einer
dünnen Wand bleibt es dunkel, weil nur zählt, was *in* einer Wand liegt.

**Abfall:** `(1 - (d/r)²)²`: in der Mitte voll, am Rand `r` ohne Kante
null. Lampen und Umgebungslicht addieren sich und enden bei Weiß.

**Eine Formel für Bild und Frage:** `GLOW_LEVEL` und die Lichtkarte teilen
Abfall, Kegel, Lampenpunkte und Wandtiefe. Ein Rust-Test vergleicht beide
an zufälligen Szenen. Sonst stünde die Figur sichtbar im Dunkeln und gälte
als entdeckt.

## Stufen

1. **Gebaut:** Wände (Vieleck, Rechteck, Kreis, Strecke, Kachelkarte),
   Lampen (Farbe, Stärke, Größe, Kegel, an/aus), Lichtkarte, Helligkeit an
   einem Punkt oder als Feld, Sichtvieleck.
2. **Später, wenn ein Spiel es braucht:** halbdurchlässige und farbige
   Wände (Fenster, Wasser), Lampen mit Bild statt Kreis, Normal-Maps.

Nicht vorgesehen: indirektes Licht (zurückgeworfen von Wänden).

## Beim Bau

* **Tempo.** Die erste Fassung brauchte für 10 Lampen (Reichweite 200) und
  80 Kisten auf 200 × 150 Punkten 7,3 ms. Die innere Schleife in `f32`
  brachte sie auf 5,8, acht statt sechzehn Lampenpunkte bei kleinen Lampen
  auf 3,2 ms; im Bild sieht man den Unterschied nicht. Größere Lampen
  nehmen bis zu sechzehn.
* **Überlagerte Lampen** kappten zuerst jeden Farbkanal einzeln, und zwei
  orange Lampen ergaben Gelb. Jetzt bleibt das Verhältnis der Kanäle.
* **Die Lichtkarte vergrößert sich nur weich, wenn das Programm
  `IMAGE_MIPMAPS` ruft.** Bilder filtert die Laufzeit sonst nicht; einen
  Befehl, der nur das einschaltet, gibt es nicht.
