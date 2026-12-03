# Gaststube

Ein Gastraum mit sechs Tischen, Theke, Säule und einer Küche hinter einer
Wand. Gäste kommen zur Tür herein, suchen sich einen freien Platz, werden
bedient und gehen wieder; drei Kellner laufen zwischen Küche und Tischen.
Wer wohin will, entscheidet das Programm -- den Weg sucht das eigene Modul
`nav` ([rust/module/nav](../../rust/module/nav/README.md)), und es lässt
die Figuren einander ausweichen, statt sie ineinander laufen zu lassen.

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/nav/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/nav` und die Bibliothek (`nav.dll`, `libnav.so`,
`libnav.dylib`) neben `main.dh` legen.

* **Klick:** der Wirt (gelb) geht dorthin; ist die Stelle versperrt, sagt
  die Kopfzeile `unreachable`.
* **T:** die Küchentür zu und wieder auf. Die Kellner nehmen sofort den
  Durchgang weiter unten.
* **N:** das Netz und die Wege aller Figuren zeigen.
* **Leertaste:** anhalten und weiter.

Die Welt steht in `welt`: ein Umriss (`NAV_SET_RECT`), Wände und Herd als
Rechtecke, die Anrichte als Vieleck, Säule und Tische als Kreise. Die
Theke ist niedrig (`blocks_sight = FALSE`): man geht nicht hindurch, sieht
aber darüber. Die Tür ist ein Hindernis, das `NAV_SET_OBSTACLE_ACTIVE`
ein- und ausschaltet; das Netz baut sich beim nächsten Bedarf neu.

Ein Gast bekommt sein Ziel mit `NAV_AGENT_SET_TARGET` und meldet über
`NAV_AGENT_STATE$`, wann er `arrived` ist. Sitzt er, wird er mit
`NAV_AGENT_SET_MODE(..., "obstacle")` zu einem Hindernis, um das die
anderen herumgehen, ohne ihn anzuschieben. Ein Schritt ist
`NAV_UPDATE(n, dt)`; gezeichnet wird aus `NAV_AGENT_POSITIONS` (x, y und
Blickwinkel je Figur).

Die Gäste würfelt das Programm selbst und mit festem Anfang, und das Modul
rechnet auf jedem System gleich: zwei Läufe mit derselben Bildzahl ergeben
dasselbe Bild.
