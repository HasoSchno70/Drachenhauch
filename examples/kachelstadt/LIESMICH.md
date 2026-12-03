# Kachelstadt

Eine Landschaft aus Kacheln, die zu ihren Nachbarn passen: Straßen mit
Kurven, Kreuzungen und Häusern am Ende, Wald, Flüsse und Brücken, wo eine
Straße den Fluss kreuzt -- erzeugt mit dem eigenen Modul `wfc`
([rust/module/wfc](../../rust/module/wfc/README.md)). Die Karte entsteht
sichtbar, ein paar Felder je Bild. Dieselbe Zahl (Keim) gibt immer
dieselbe Karte.

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/wfc/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/wfc` und die Bibliothek (`wfc.dll`, `libwfc.so`,
`libwfc.dylib`) neben `main.dh` legen.

* **Leertaste:** die nächste Karte (Keim + 1).
* **B:** Rand aus Gras an und aus -- dann läuft keine Straße und kein
  Fluss aus der Karte.
* **M:** das Beispielmodell: Räume mit Türen, gelernt aus einer Vorlage
  von 16 × 16 Feldern (`WFC_SAMPLE`).

Jede Kachel hat vier Kanten: `"g"` Gras, `"s"` Straße, `"w"` Wasser.
`kachel` legt sie mit ihren Drehungen an (`WFC_TILE`) und merkt sich die
Kanten, damit das Programm weiß, wie es eine Nummer zeichnet. Die
Hauptschleife ruft je Bild `WFC_STEP` und zeichnet, was schon entschieden
ist; nach einem Widerspruch fängt `WFC_RESET` von vorn an.
