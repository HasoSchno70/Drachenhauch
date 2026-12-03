# Kramladen

Ida steht beim Krämer: links ihre Ausrüstung, in der Mitte der Rucksack,
rechts das Regal, darunter die Werkbank und eine Wundertüte. Was
hineinpasst, was zu schwer ist und wer den Helm tragen darf, weiß das
eigene Modul `items` ([rust/module/items](../../rust/module/items/README.md));
was der Krämer dazu sagt, kommt aus dem Modul `story`
([rust/module/story](../../rust/module/story/README.md)).

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt beide Module nach `pakete/` (sie stehen in
`paket.json`). Wer sie selbst baut: `cargo build --release` in
`rust/module/items` und `rust/module/story` und die Bibliotheken
(`items.dll`, `libitems.so`, `libitems.dylib` …) neben `main.dh` legen.

* **Links ziehen:** einen Stapel verschieben. Aus dem Regal heißt das
  kaufen, ins Regal verkaufen, auf Ida anlegen.
* **Rechtsklick:** im Regal ein Stück kaufen; im Rucksack anlegen, sonst
  den Stapel teilen; was angelegt ist, kommt zurück in den Rucksack.
* **Klick auf ein Rezept oder die Wundertüte:** herstellen, kaufen.
* **S:** den Rucksack sortieren.
* **F5 / F9:** den Stand sichern und laden (`spielstand.txt`).

Gegenstände, Behälter, Rezepte und die Wundertüte stehen in `laden.items`.
Wer dort eine Zeile ändert, ändert das Spiel: größere Stapel, ein leichterer
Schild, andere Zutaten. Ein neuer Gegenstand braucht in `main.dh` nur noch
sein Bild (`bild`).

Der Krämer antwortet mit den Worten, die `ITEMS_REASON$` liefert: `full`,
`weight`, `need` und die anderen sind Knoten in `kraemer.story`. Geld ist
auch nur ein Gegenstand; ein Kauf verschiebt Münzen vom Geldbeutel in die
Kasse, und die Kasse kann leer werden.

Gewürfelt wird mit festem Keim: wer dasselbe tut, zieht aus der ersten
Wundertüte immer dasselbe.
