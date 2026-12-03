# Wache

Zwei Wachen gehen ihre Runde über den Burghof, ein Dieb will an die Truhe.
Was jede Figur tut, entscheidet ein Verhaltensbaum aus
[`hof.behavior`](hof.behavior); das Programm sieht nach, wer wen sieht,
führt die Aktionen aus und zeichnet rechts den Baum der gewählten Figur
mit dem Ergebnis jedes Knotens im letzten Tick. Dahinter steht das eigene
Modul `behavior` ([rust/module/behavior](../../rust/module/behavior/README.md)).

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/behavior/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/behavior` und die Bibliothek (`behavior.dll`,
`libbehavior.so`, `libbehavior.dylib`) neben `main.dh` legen.

* **Tab, Klick auf eine Figur:** ihren Baum zeigen.
* **Leertaste:** anhalten und weiter.
* **R:** von vorn.

In der Baumansicht ist gelb, was läuft, grün, was gelang, rot, was
scheiterte, und grau, was im letzten Tick nicht dran war.

Die Wachen teilen einen Baum (`BEHAVIOR_COPY` -- jede hat ihre eigenen
Variablen): zuschlagen, wenn der Dieb nah ist, verfolgen, solange sie ihn
sieht (höchstens 6 Sekunden, dann 3 verschnaufen), an der letzten Spur
suchen, sonst `run patrouille`. Der Dieb flieht, solange er sich
verfolgt fühlt, bringt Beute zum Tor, stiehlt an der Truhe, lauert, wenn
eine Wache nah ist, und schleicht sonst zur Truhe.

Jeden Schritt setzt das Programm, was die Figuren wahrnehmen
(`BEHAVIOR_SET`: `sieht`, `abstand`, `bedroht`, `gefahr`, `an_der_truhe`),
tickt die Bäume (`BEHAVIOR_TICK`) und führt die laufende Aktion ein Stück
weiter aus (`BEHAVIOR_ACTION$`); ist sie fertig, meldet es
`BEHAVIOR_SUCCEED`. Verdrängt ein vorderer Zweig die laufende Aktion,
nennt `BEHAVIOR_ABORTED$` sie; das Protokoll des Programms (`notieren`)
hält beides fest.

Die Bäume lassen sich ändern, ohne das Programm anzufassen: die Reihenfolge
im `select` des Diebs, die Zeiten von `cooldown` und `timeout`, eine
andere Runde in `patrouille`.
