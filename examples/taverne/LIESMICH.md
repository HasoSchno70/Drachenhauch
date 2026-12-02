# Taverne

Ein Gespräch in der Taverne zum Drachenhauch: die Wirtin Berta, eine
Gestalt im Umhang, eine Karte zum Drachen -- kaufen oder darum würfeln.
Was gesagt wird und welche Antworten es gibt, steht in
[`taverne.story`](taverne.story); das Programm zeichnet nur die Stube, die
Figuren und den Kasten mit Text und Antworten. Dahinter steht das eigene
Modul `story` ([rust/module/story](../../rust/module/story/README.md)).

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/story/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/story` und die Bibliothek (`story.dll`, `libstory.so`,
`libstory.dylib`) neben `main.dh` legen.

* **Leertaste, Enter, Klick:** weiter; eine Zeile, die noch erscheint,
  zuerst ganz zeigen.
* **1-9, Pfeile, Enter, Klick:** eine Antwort wählen.
* **F5 / F9:** Spielstand sichern und laden (`spielstand.txt`) -- er hält
  Gold, Bier, Karte, wer schon was gesagt hat und die Stelle im Gespräch.

Die Hauptschleife fragt `STORY_NEXT`, bis eine Zeile oder eine Auswahl
kommt. Eine Zeile bringt Sprecher, Text und Marken (`#froh`, `#ernst`,
`#fluestert` -- daraus macht das Programm das Gesicht), eine Auswahl die
Antworten, die gerade gelten: „Ein Bier“ nur mit 2 Gold, „Was gibt es
Neues?“ nur einmal, die Frage nach der Gestalt erst nach den Gerüchten.
Eigene Befehle der Geschichte führt das Programm aus: `<<give Karte>>`
zeigt den Fund, `<<light dunkel>>` dimmt die Lampe, `<<wait 0.6>>` lässt
die Würfel rollen.

Die Geschichte lässt sich ändern, ohne das Programm anzufassen: eine neue
Antwort, ein neuer Knoten, eine neue Figur (dann zeichnet das Programm sie
noch nicht -- sie spricht aus dem Off).
