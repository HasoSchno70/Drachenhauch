# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Was hier steht, gehört
in den ersten Abschnitt „Was sich für bestehende Programme ändert“.

* **Audio: eine Wiederholung bleibt, wo sie war.** `AUDIO_PLAY(ch, 3)` mit
  `AUDIO_SET_PAN` (oder `AUDIO_PAN`, `_PAN_POS`, `_PAN_SLIDE`) klang bisher
  nur beim ersten Mal an seinem Platz, jede Wiederholung wieder in der Mitte;
  jetzt behält sie ihn wie schon `AUDIO_AUTOPAN`. Neu dazu `AUDIO_GET_PAN(ch)`:
  wo der zuletzt gestartete Klang steht (-1 .. 1), auch mitten in einer
  Wanderung oder einem Pendel.
* **Bilder: weich vergrößern ohne Mipmaps.** `IMAGE_SET_SMOOTH(image, on)`
  und `IMAGE_GET_SMOOTH(image)`; bisher ging das nur über `IMAGE_MIPMAPS`
  (glow brauchte es für seine Lichtkarte). Behoben dabei: Schrieb die
  Leinwand (`IMAGE_FILL_RECT` & Co.) oder ein eigenes Modul in ein Bild ohne
  Alpha, verlor es Mipmaps und Glättung.
Für den Abschnitt „Neu“ nach 2026.59: **Modul `hop`** -- bis zu vier Spieler
zugleich, Kisten zum Schieben und Werfen, Seile zum Schwingen, an Kanten festhalten, Plattformen, die um Ecken fahren, unter der Figur
wegfallen oder im Wechsel fest und durchlässig sind, Luft, die beim Tauchen
knapp wird, Power-ups ohne Programmzeile (auch zum Wachsen), Gleiten, Stampfen, Schießen, Tore, Schalter auf Zeit, Panzer zum Wegtreten, Eis zum Rutschen, Schwung und Rollen, Regen, Schnee, Laub und Nebel, Gegner an Wänden und Decken, Bosse mit Phasen, geheime Räume, Loopings, Ringe, die ein Treffer verstreut, eine Kamera, die von selbst weiterfährt, ein Bild, das sich für mehrere Spieler teilt, eine fertige Zeichenhilfe (`hop/view.dh`) und ein Editor zum Malen der Level (`hop/editor.dh`)
([Handbuch](../modul-hop.md), Beispiel `examples/laternenwald`).

Was bis 2026.59 hier stand, ist in die Notizen der jeweiligen Fassung
(`docs/releases/`) eingegangen; die volle Liste steht in der Geschichte dieser Datei (git).
