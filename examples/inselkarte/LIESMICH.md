# Inselkarte

Eine Insel aus Rauschen mit Strand, Steppe, Wiese, Wald, Gebirge und
Gipfeln, dazu Flüsse, zwölf Provinzen und Städte -- erzeugt mit dem eigenen
Modul `mapgen` ([rust/module/mapgen](../../rust/module/mapgen/README.md)).
Dieselbe Zahl (Keim) gibt immer dieselbe Insel.

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/mapgen/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/mapgen` und die Bibliothek (`mapgen.dll`, `libmapgen.so`,
`libmapgen.dylib`) neben `main.dh` legen.

* **Leertaste:** die nächste Insel (Keim + 1).
* **P:** Provinzgrenzen an und aus.
* Die Maus zeigt rechts Gelände, Provinz und Fluss unter dem Zeiger.

Die ganze Insel entsteht in `erzeugen` mit einem guten Dutzend Aufrufen:
Rauschen, zum Rand absenken, 45 % Meer über `MAPGEN_QUANTILE`, Gelände
über `MAPGEN_CLASSIFY` aus Höhe und Feuchte, `MAPGEN_REGIONS`,
`MAPGEN_RIVERS`, `MAPGEN_POINTS`. Gezeichnet wird einmal in ein Bild.
