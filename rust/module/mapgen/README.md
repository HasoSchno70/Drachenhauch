# mapgen -- map generation for Drachenhauch / Karten erzeugen für Drachenhauch

A module of its own (native library), not part of the runtime: islands,
continents, caves, regions, rivers and places from one seed, as layers in
the index order of the grid module.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Inseln,
Kontinente, Höhlen, Provinzen, Flüsse und Orte aus einem Keim, als Ebenen
in der Indexfolge des Moduls grid.

```bash
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-mapgen/drachenhauch-modul-mapgen.zip --als mapgen
```

```basic
IMPORT "mapgen"
DIM m AS MAPGEN = MAPGEN_NEW(96, 60, seed: 4, layout: "hex")
MAPGEN_NOISE(m, "hoehe", scale: 20, octaves: 5)
MAPGEN_FALLOFF(m, "hoehe")
MAPGEN_NORMALIZE(m, "hoehe")
DIM meer AS FLOAT = MAPGEN_QUANTILE(m, "hoehe", 0.45)
DIM gelaende AS ARRAY OF INTEGER = MAPGEN_CLASSIFY(m, "hoehe", [meer, 0.8])
```

| Command / Befehl | What it does / Was es tut |
|---|---|
| `MAPGEN_NEW(width, height, seed = 0, layout = "square", offset = "odd") AS MAPGEN` | a map; layout square, square8, hex, hex-flat / eine Karte |
| `MAPGEN_NOISE`, `MAPGEN_RANDOM`, `MAPGEN_FILL`, `MAPGEN_SET` | write a layer / eine Ebene schreiben |
| `MAPGEN_APPLY`, `MAPGEN_COMBINE`, `MAPGEN_FALLOFF`, `MAPGEN_NORMALIZE`, `MAPGEN_SMOOTH` | compute on layers / auf Ebenen rechnen |
| `MAPGEN_QUANTILE`, `MAPGEN_GET`, `MAPGEN_GET_INT`, `MAPGEN_CLASSIFY` | read results / Ergebnisse lesen |
| `MAPGEN_CAVES`, `MAPGEN_LABEL`, `MAPGEN_REGIONS`, `MAPGEN_RIVERS`, `MAPGEN_POINTS` | caves, areas, regions, rivers, places / Höhlen, Gebiete, Provinzen, Flüsse, Orte |
| `MAPGEN_WIDTH`, `MAPGEN_HEIGHT`, `MAPGEN_SET_SEED`, `MAPGEN_FREE` | the handle / das Handle |

Manual / Handbuch: [docs/modul-mapgen.md](../../../docs/modul-mapgen.md),
[docs/en/modul-mapgen.md](../../../docs/en/modul-mapgen.md). Example /
Beispiel: [examples/inselkarte](../../../examples/inselkarte/LIESMICH.md).

Built by `.github/workflows/modul-release.yml` (tag `modul-mapgen-<n>`) for Windows,
Linux x86_64/aarch64 and macOS. Source: `src/lib.rs` (the commands),
`src/karte.rs` (the methods, `cargo test`). No crates besides the module
interface. The same seed gives the same map on every system.
