# Nachtmuseum

Ein Dieb schleicht nachts durch ein Museum, sammelt vier Juwelen und
verschwindet durch die Tür links unten. Lampen werfen Schatten an Wänden
und Säulen, zwei Wächter gehen mit Taschenlampen ihre Runde. Das Licht
rechnet das eigene Modul `glow`
([rust/module/glow](../../rust/module/glow/README.md)).

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/glow/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/glow` und die Bibliothek (`glow.dll`, `libglow.so`,
`libglow.dylib`) neben `main.dh` legen.

* **Pfeile oder WASD:** schleichen.
* **Leertaste:** die Lampe daneben löschen oder anzünden.
* **V:** zeigen, was die Wächter sehen.
* **R:** von vorn.

Im Strahl einer Taschenlampe wird man immer entdeckt. Einen Wächter, der
nur in die Richtung schaut, stört man erst, wenn man hell steht. Der
Balken *Licht* zeigt, wie hell: `GLOW_LEVEL` an der Stelle des Diebs.

Die Karte steht als Text in `plan`. Alle Wände zusammen sind **eine**
Wand (`GLOW_WALL_ADD_TILES`), die Säulen sind Kreise. Jeder Wächter hat
zwei Lampen: die Taschenlampe und eine mit Stärke 0, die nicht leuchtet
und nur sein Blickfeld ist. `GLOW_LIGHT_REACHES` fragt beide.

Gezeichnet wird in `zeichnen`: erst die Szene in voller Helligkeit, dann
die Lichtkarte aus `GLOW_RENDER` mit `BLEND_MODE("multiply")` darüber,
zuletzt die Anzeige, die immer hell bleibt.
