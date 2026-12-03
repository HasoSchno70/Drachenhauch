# Laternenwald

Ein kleines Jump-and-Run in zwei Leveln: Eine Laternenwärterin zündet im
Nachtwald die Laternen an, sammelt Lichter und fährt auf Flößen und
Blättern. Bewegung, Schrägen, Plattformen, Leiter und Wasser rechnet das
eigene Modul `hop`
([rust/module/hop](../../rust/module/hop/README.md)).

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/hop/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/hop` und die Bibliothek (`hop.dll`, `libhop.so`,
`libhop.dylib`) neben `main.dh` legen.

* **Pfeile oder A/D:** laufen; hoch und runter auf der Leiter und im Wasser.
* **Leertaste oder W:** springen. Wer gedrückt hält, springt höher.
* **Runter + Leertaste:** durch ein Brett nach unten.
* **R:** zurück zur letzten Laterne.
* **Gamepad:** Kreuz oder Stick, A springt.

Figur, Dinge und Level stehen in `wald.hop`. Ein Level ist ein Bild aus
Zeichen: `#` Erde, `/` und `\` Schrägen, `=` Bretter, `o` ein Licht. Zum
Ausprobieren reicht es, dort Zahlen oder Zeichen zu ändern.

`main.dh` liest die Tasten, zeichnet und entscheidet, was ein Ereignis
bedeutet: Der Pilz stößt die Figur mit `HOP_PUSH` nach oben, die Feder gibt
ihr mit `HOP_SET` einen zweiten Sprung in der Luft.
