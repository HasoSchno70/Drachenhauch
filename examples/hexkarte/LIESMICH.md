# Hexkarte

Eine Karte aus Sechsecken mit Gelände, eine Einheit und der billigste Weg
zum Ziel -- gebaut mit dem eigenen Modul `grid`
([rust/module/spielfeld](../../rust/module/spielfeld/README.md)).

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/grid/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/spielfeld` und die Bibliothek (`grid.dll`, `libgrid.so`,
`libgrid.dylib`) neben `main.dh` legen.

* **Linksklick** wählt ein Ziel; der Weg erscheint rot, daneben Schritte
  und Kosten.
* **Rechtsklick** oder Enter: die Einheit zieht ans Ziel.
* **V** schaltet das Sichtfeld an: Wald und Berge verdecken, was dahinter
  liegt.
* Gelb umrandet ist, was die Einheit mit 6 Bewegungspunkten erreicht.

Gelände: Wiese kostet 1, Wald 2, Hügel 3, die Furt 4; Berge und Wasser
sind gesperrt. Die Karte steht als Text oben in `main.dh` und geht mit
`GRID_SET_ALL` auf einmal ins Modul.
