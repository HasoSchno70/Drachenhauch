# Entwurf: das Modul nav (Navigation in freien Welten)

Stand 2026-12-02. Ein eigenes Modul (`rust/module/nav`, wie grid, mapgen,
wfc, story und behavior), kein Teil der Laufzeit. Stufen 1 und 2 sind
gebaut (Handbuch [modul-nav.md](../modul-nav.md)); wo der Bau vom Entwurf
abweicht, steht unter *Beim Bau* am Ende.

## Wozu

grid sucht Wege von Feld zu Feld, behavior entscheidet, *was* eine Wache
tut. Was fehlt, ist das Dazwischen: Eine Figur läuft frei durch einen Raum
aus Wänden, Tischen und Türen. Sie bleibt an keiner Ecke hängen und geht
nicht durch eine Säule. Zwanzig Gäste laufen nicht ineinander. Bisher
legt man dafür ein `astar`-Gitter über die Welt. Das ergibt Zickzack-Wege
entlang der Kästchen, und gegen andere Figuren hilft es nicht.

Das Modul rechnet drei Dinge, die zusammengehören:

1. **Ein Navigationsnetz** (Navmesh): die begehbare Fläche als Dreiecke,
   gebaut aus Umriss und Hindernissen.
2. **Wege und Fragen** an das Netz: kürzester Weg (geglättet, an Ecken
   entlang), nächster begehbarer Punkt, Sichtlinie, Strahl, Zufallspunkt.
3. **Figuren** (Agenten): Sie folgen ihrem Weg und weichen einander aus.
   Das Modul bewegt sie oder sagt nur die gewünschte Geschwindigkeit, wenn
   das Programm selbst bewegt (Physik).

Wie bei den anderen Modulen rechnet nav nur. Was gezeichnet wird und wie
eine Figur aussieht, entscheidet das Programm.

## Name

`nav` (`NAV_*`, Typ `NAV`). Kein eingebautes Modul und kein Befehl heißt so
(`preprocess::MODULES`, `builtin_index.json` geprüft). `NAVMESH_` wäre zu
lang für Befehle, die man je Bild ruft, und träfe nur den ersten der drei
Teile. Der Ordner heißt `rust/module/nav`, die Bibliothek `nav.dll` bzw.
`libnav.so`.

## Die Welt im Handle

Ein `NAV`-Handle hält alles: Umriss, Hindernisse, Flächen mit Kosten, das
gebaute Netz und die Figuren. Wegsuche und Ausweichen brauchen ohnehin
alles zusammen. Ein Handle je Ebene oder Raum. Ein zweites für große
Figuren, siehe *Radius*.

**Koordinaten** sind Weltkoordinaten in der Einheit des Programms
(meist Pixel), y nach unten wie auf dem Schirm und in grid. Mit
`CAMERA_SET` passt das ohne Umrechnung.

**Umriss:** `NAV_NEW(radius)` ist zunächst eine unbegrenzte Ebene.
`NAV_SET_BOUNDS(nav, punkte)` gibt einen Umriss (Polygon), `NAV_SET_RECT`
ein Rechteck. Außerhalb ist nichts begehbar.

**Hindernisse** sind Polygone, Rechtecke oder Kreise (als Vieleck). Jedes
bekommt eine Nummer: `NAV_ADD_OBSTACLE(nav, punkte, blocks_sight = TRUE)`,
`NAV_ADD_RECT`, `NAV_ADD_CIRCLE`. Mit der Nummer lässt es sich entfernen
oder ein- und ausschalten (`NAV_SET_OBSTACLE_ACTIVE`: die Tür geht auf).
Hindernisse dürfen sich überlappen und konkav sein.

**Flächen mit Kosten** (Stufe 3, noch nicht gebaut;
`NAV_ADD_AREA` mit Punkten und Kosten): Sumpf kostet 3,
Straße 0,5. Der Weg meidet teure Flächen, durchquert sie aber, wenn es
anders nicht geht. Kosten 0 oder weniger sind ein Fehler; gesperrt ist ein
Hindernis.

Punkte gehen als flaches `ARRAY OF FLOAT` `[x0, y0, x1, y1, …]` hinüber,
dieselbe Form wie Pfade zurück. Eine ungerade Zahl von Werten oder weniger
als drei Punkte ist ein Fehler, der den Befehl nennt.

## Das Netz

**Gebaut wird beim ersten Bedarf.** Jede Änderung an Umriss, Hindernissen
oder Flächen markiert das Netz als veraltet. Die nächste Frage (`NAV_PATH`,
`NAV_UPDATE` …) baut es neu. Mit `NAV_BUILD` lässt sich der Zeitpunkt selbst
wählen, etwa beim Laden einer Ebene. Stufe 1 baut immer das ganze Netz neu.
Ziel: unter 5 ms für 300 Hindernisse, gemessen im Beispiel. Liegt es
darüber, kommen in einer späteren Stufe Kacheln, die einzeln neu gebaut
werden.

**Radius:** Eine Figur ist ein Kreis, kein Punkt. Damit ihr Mittelpunkt
auf dem Netz bleiben darf, wächst jedes Hindernis beim Bau um den Radius
des Handles (`NAV_NEW(radius)`), und der Umriss schrumpft um ihn. Das ist
gerechnet wie die Minkowski-Summe, aber ohne Polygon-Vereinigung:

* Jedes Hindernis wird zu mehreren Stücken: das Polygon selbst, je Kante
  ein Rechteck der Breite `2·radius`, je Ecke ein Kreis als Achteck,
  umschrieben, damit keine Figur die Wand streift.
* Alle Kanten aller Stücke gehen als Zwangskanten in eine **eingeschränkte
  Delaunay-Triangulierung** (CDT). Schneiden sich zwei Kanten, werden sie
  am Schnittpunkt geteilt.
* Danach liegt jedes Dreieck ganz innerhalb oder ganz außerhalb jedes
  Stücks. Ein Dreieck ist **gesperrt**, wenn sein Schwerpunkt in einem
  Stück eines aktiven Hindernisses oder außerhalb des Umrisses liegt. Die
  Vereinigung überlappender, auch konkaver Hindernisse fällt so von selbst
  ab. Die Kosten eines Dreiecks sind die der Fläche, in der sein
  Schwerpunkt liegt (überlappen Flächen, gilt die zuletzt angelegte).

Figuren mit kleinerem Radius nutzen dasselbe Netz (etwas zu vorsichtig an
Wänden). Größere brauchen ein zweites Handle mit eigenem Radius, wie
Recast es auch macht. Eine Welt, zwei Handles, die Hindernisse zweimal
angelegt. Das Programm baut sie ohnehin aus derselben Quelle (Tiled-Karte,
eigene Liste).

**Sicht ist nicht Weg:** `NAV_LINE_OF_SIGHT` und `NAV_RAYCAST` mit
`"sight"` prüfen gegen die *echten* Umrisse der Hindernisse, nicht gegen
die aufgeblasenen. Hindernisse mit `blocks_sight = FALSE` lassen den Blick
durch: Zaun, Wasser, niedrige Theke. Das entspricht `sichtdicht` in grid.

## Wege

`NAV_PATH(nav, x1, y1, x2, y2)` liefert den Weg als `ARRAY OF FLOAT`
`[x0, y0, x1, y1, …]`: Start, die Ecken, an denen er abknickt, Ziel.

1. Start und Ziel werden auf das Netz gezogen, falls sie daneben liegen
   (nächster begehbarer Punkt; eine Figur, die halb in der Wand steht,
   findet so trotzdem heraus).
2. ~~A* über die Dreiecke, dann der Trichter-Algorithmus~~ -- gebaut ist
   die Suche nach **Polyanya** (Cui, Harabor, Grastien 2017), die den
   streng kürzesten Weg findet (siehe *Beim Bau*): Knoten sind
   Kantenstücke, die eine Wurzel ganz sieht; wo die Sicht an einer Ecke am
   Rand abreißt, wird die Ecke Wurzel.

Ist das Ziel nicht erreichbar (anderer Raum, Tür zu), ist das Feld leer,
wie bei `GRID_PATH`. `NAV_PATH_TO_NEAREST` geht stattdessen so nah heran
wie möglich. Der Rust-Test `weg_ist_der_kuerzeste` vergleicht 300
Zufallswege mit dem kürzesten Weg im Sichtbarkeitsgraphen.

## Figuren

`NAV_AGENT_ADD(nav, x, y, radius, speed)` gibt eine Nummer (je Handle,
ab 1, nie wiederverwendet). Figuren sind keine eigenen Handles: Ausweichen
braucht ohnehin alle gemeinsam, und zweihundert Handles für zweihundert
Gäste wären nur Verwaltung.

`NAV_UPDATE(nav, dt)` rechnet einen Schritt für alle:

1. **Weg folgen:** Hat die Figur ein Ziel (`NAV_AGENT_SET_TARGET`), sucht
   das Modul den Weg einmal und steuert die nächste Ecke an. Es bremst vor
   dem Ziel (*arrive*) und sucht neu, wenn sich das Netz geändert hat.
2. **Ausweichen:** Aus der gewünschten Geschwindigkeit wird mit **ORCA**
   (Optimal Reciprocal Collision Avoidance, das Verfahren hinter RVO2) eine,
   die in den nächsten Sekunden niemanden trifft. Beide Seiten weichen je
   zur Hälfte aus, so entsteht kein Tanz. Nachbarn findet ein Gitter,
   nicht der Vergleich aller mit allen.
3. **Auf dem Netz bleiben:** Wer nach dem Schritt neben dem Netz stünde,
   gleitet an der Kante entlang.

**Bewegen oder nur steuern** (`NAV_AGENT_SET_MODE`):

| Modus | Was `NAV_UPDATE` tut | Wofür |
|---|---|---|
| `"move"` (Vorgabe) | rechnet die Geschwindigkeit und bewegt die Figur | Gäste, Wachen, Tiere |
| `"steer"` | rechnet nur die Geschwindigkeit (`NAV_AGENT_VELOCITY`) | Figuren mit `physics2d`: Das Programm gibt sie dem Körper und meldet die Lage mit `NAV_AGENT_SET_POS` zurück |
| `"obstacle"` | bewegt nichts, die anderen weichen aus | die Spielfigur, die der Spieler lenkt |

**Was eine Figur sonst tun kann**, statt einem Ziel zu folgen (gebaut als
je ein Befehl statt eines `NAV_AGENT_SET_STEERING` mit der Art als Text, damit jede
Art ihre eigenen, benannten Parameter hat): `NAV_AGENT_WANDER`
(umherstreifen in einem Kreis), `NAV_AGENT_FLEE` (fliehen vor einem Punkt,
bis Abstand erreicht), `NAV_AGENT_FOLLOW` (einer anderen Figur mit Abstand
folgen). Schwärme
(`"flock"`: Trennung, Ausrichtung, Zusammenhalt in einer Gruppe) kommen in
Stufe 3, siehe unten.

**Zustand:** `NAV_AGENT_STATE$` ist `idle`, `moving`, `arrived`,
`unreachable` oder `stuck` (seit 2 s kaum vorangekommen). Das passt zu
behavior: Die Aktion `do gehe_zu` endet mit `BEHAVIOR_SUCCEED`, sobald
`arrived` kommt, und mit `BEHAVIOR_FAIL` bei `unreachable` oder `stuck`.

```basic
IMPORT "nav"
DIM n AS NAV = NAV_NEW(10)
NAV_SET_RECT(n, 0, 0, 800, 600)
NAV_ADD_RECT(n, 300, 200, 120, 60)              ' Theke
DIM tuer AS INTEGER = NAV_ADD_RECT(n, 600, 0, 20, 80)
DIM kellner AS INTEGER = NAV_AGENT_ADD(n, 50, 50, 10, 120)
NAV_AGENT_SET_TARGET(n, kellner, 700, 500)
DO
    IF KEY_HIT(KEY_T) THEN NAV_SET_OBSTACLE_ACTIVE(n, tuer, NOT NAV_OBSTACLE_ACTIVE(n, tuer))
    NAV_UPDATE(n, DELTA())
    CIRCLE(NAV_AGENT_X(n, kellner), NAV_AGENT_Y(n, kellner), 10, YELLOW)
    FLIP
LOOP
```

## Befehle

| Befehl | |
|---|---|
| `NAV_NEW(radius = 0)`, `NAV_FREE` | eine Welt; `radius` = Abstand der Figurenmitten zu Wänden |
| `NAV_SET_BOUNDS(nav, points)`, `NAV_SET_RECT(nav, x, y, w, h)` | Umriss |
| `NAV_ADD_OBSTACLE(nav, points, blocks_sight = TRUE)`, `NAV_ADD_RECT(nav, x, y, w, h, blocks_sight = TRUE)`, `NAV_ADD_CIRCLE(nav, x, y, r, blocks_sight = TRUE)` | Hindernis, liefert die Nummer |
| `NAV_REMOVE_OBSTACLE`, `NAV_SET_OBSTACLE_ACTIVE`, `NAV_OBSTACLE_ACTIVE` | Tür auf, Tür zu |
| `NAV_ADD_AREA` (nav, points, cost), `NAV_REMOVE_AREA` | Fläche mit Kosten (Stufe 3) |
| `NAV_BUILD(nav)`, `NAV_TRIANGLES(nav) AS ARRAY OF FLOAT`, `NAV_TRIANGLE_COUNT` | Netz bauen und zum Zeichnen (6 Werte je Dreieck); die Kosten je Dreieck kommen mit Stufe 3 |
| `NAV_PATH(nav, x1, y1, x2, y2) AS ARRAY OF FLOAT`, `NAV_PATH_TO_NEAREST`, `NAV_PATH_LENGTH(path)` | Wege |
| `NAV_IS_WALKABLE(nav, x, y)`, `NAV_NEAREST(nav, x, y) AS ARRAY OF FLOAT`, `NAV_RANDOM_POINT(nav, x = 0, y = 0, r = -1)` | Punkte |
| `NAV_RAYCAST(nav, x1, y1, x2, y2, mode = "walk") AS ARRAY OF FLOAT`, `NAV_LINE_OF_SIGHT(nav, x1, y1, x2, y2)` | Strahl bis zur Wand (`"walk"` gegen das Netz, `"sight"` gegen echte Umrisse), Sichtlinie |
| `NAV_AGENT_ADD(nav, x, y, radius, speed)`, `NAV_AGENT_REMOVE`, `NAV_AGENT_COUNT`, `NAV_AGENT_IDS` | Figuren |
| `NAV_AGENT_SET_TARGET`, `NAV_AGENT_STOP`, `NAV_AGENT_WANDER`, `NAV_AGENT_FLEE`, `NAV_AGENT_FOLLOW`, `NAV_AGENT_SET_MODE`, `NAV_AGENT_SET_SPEED`, `NAV_AGENT_SET_POS` | was eine Figur tut |
| `NAV_UPDATE(nav, dt)` | ein Schritt für alle |
| `NAV_AGENT_X`, `NAV_AGENT_Y`, `NAV_AGENT_ANGLE`, `NAV_AGENT_VELOCITY`, `NAV_AGENT_STATE$`, `NAV_AGENT_PATH` | Abfragen je Figur |
| `NAV_AGENT_POSITIONS(nav) AS ARRAY OF FLOAT` | alle auf einmal `[x, y, Winkel, …]` in der Folge von `NAV_AGENT_IDS`, zum Zeichnen in einer Schleife |
| `NAV_SET_SEED` | Keim für `wander` und `NAV_RANDOM_POINT` |

Gebaut sind es 42 Befehle. Jede Abfrage, die das Programm je Figur und Bild stellen
würde, gibt es auch für alle auf einmal: Ein Modulbefehl kostet rund
120 ns, bei zweihundert Figuren und drei Abfragen sind das 72 µs je Bild,
mit `NAV_AGENT_POSITIONS` 1 µs.

## Gleich auf jedem System

Dieselben Eingaben ergeben auf jedem System dieselben Wege und Bewegungen,
wie bei mapgen und wfc. Dazu: `f64` durchweg, kein Faden, keine
`HashMap`-Reihenfolge in der Rechnung. ORCA rechnet erst die neuen
Geschwindigkeiten aller Figuren und bewegt dann alle, damit die
Reihenfolge der Nummern nichts ändert. Die Triangulierung nimmt exakte
Prädikate (`robust`), sonst kippen fast kollineare Punkte je nach
Prozessor anders.

## Crates

* **`spade`** (MIT OR Apache-2.0) für die CDT: exakte Prädikate, Zwangskanten,
  Schnitte von Zwangskanten. Eine robuste CDT selbst zu schreiben wäre der
  größte und fehleranfälligste Teil des Moduls. Beim Bau zu prüfen: ob
  `add_constraint_and_split` in der aktuellen Fassung Schnitte so teilt
  wie oben angenommen, und die Größe der Bibliothek (Ziel unter 1 MB).
* **ORCA selbst** (rund 400 Zeilen: Halbebenen und ein kleines lineares
  Programm, nach dem Aufsatz von van den Berg u. a.). `dodgy_2d` (MIT OR
  Apache-2.0) gäbe es fertig. Selbst geschrieben behalten wir aber die
  Reihenfolge und damit „gleich auf jedem System“ in der Hand, und eine
  Abhängigkeit weniger muss mitgepflegt werden.
* A*, Trichter, Strahl, Gitter für Nachbarn: selbst, ohne Crate.

## Fehler

* Ungültiges oder freigegebenes Handle: wie überall
  („NAV_PATH: ungueltiges NAV-Handle 7“).
* Unbekannte Figur oder Hindernisnummer:
  „NAV_AGENT_X: keine Figur 12 in diesem NAV“.
* Punkte: ungerade Zahl, weniger als drei, nicht endlich (NaN, ∞), über
  1e9. Ein Polygon, das sich selbst schneidet oder keine Fläche hat, ist
  gebaut ein **Fehler** (nicht, wie hier zuerst gedacht, erlaubt): die
  Zerlegung in konvexe Teile setzt ein einfaches Vieleck voraus.
* Kein Weg ist kein Fehler (leeres Feld, Zustand `unreachable`).

## Stufen

1. **Netz und Wege:** Umriss, Hindernisse (an/aus), Radius, `NAV_PATH`,
   Punkte, Strahl, Sicht, `NAV_TRIANGLES`. Rust-Tests: Weg nie durch ein
   Hindernis (Stichproben gegen ein feines Raster), Trichter kürzer oder
   gleich dem Kantenmittenweg, überlappende und konkave Hindernisse,
   gleiche Ergebnisse nach Neubau.
2. **Figuren:** Weg folgen, ORCA, auf dem Netz bleiben, die drei Modi,
   `wander`/`flee`/`follow`, Zustände. Rust-Tests: zwei Figuren auf
   Gegenkurs treffen sich nie, achtzig Figuren durch eine Tür kommen alle
   an (ohne `stuck`), bitgleiche Lagen nach 1000 Schritten.
3. **Flächen mit Kosten und Schwärme** (`NAV_ADD_AREA`, `"flock"`).

Vorschlag: 1 und 2 in einem PR, wie bei den bisherigen Modulen, dazu das
Beispiel. 3 folgt, wenn das Beispiel zeigt, dass es fehlt.

**Beispiel `examples/gaststube`:** ein Gastraum mit Theke, Tischen und zwei
Türen. Kellner laufen zwischen Theke und Tischen, Gäste kommen herein,
setzen sich und gehen wieder. Ein Klick schickt den Wirt irgendwohin,
`T` schließt eine Tür (die Wege biegen sich sofort um), `N` zeigt das Netz
und die Wege. Prüfung wie bei den anderen Modulen: `modul_nav.dhtest` baut
das Modul, ruft jeden Befehl, prüft Fehler und Grabstein und Englisch, das
Beispiel mit `--check` und als Bild nach einigen Sekunden.

## Was nicht drin ist

* **3D:** Ein Navmesh für `g3d`-Welten mit Höhen, Treppen und Rampen ist
  Recast in voller Größe und ein eigenes Modul (wenn überhaupt, als
  Anbindung an `recastnavigation` in Rust).
* **Kacheln** für riesige, laufend veränderte Welten: erst wenn der Neubau
  messbar zu langsam ist.
* **Sprünge und Teleporter** (Verbindungen außerhalb des Netzes,
  Off-Mesh-Links): später möglich als `NAV_ADD_LINK(nav, x1, y1, x2, y2,
  cost)`.

## Entschieden (2026-12-02)

1. **Name** `nav`: ja.
2. **`spade` als Crate** für die Triangulierung, ORCA selbst: ja.
3. **Ein Radius je Handle**, große Figuren in einem zweiten Handle: ja.
4. **Umfang des ersten PRs:** Stufen 1 und 2 samt Beispiel gaststube,
   Stufe 3 später: ja.

## Beim Bau

* **spade 2.15** tut, was oben angenommen ist: `add_constraint_and_split`
  teilt sich kreuzende Zwangskanten am Schnittpunkt. Die Bibliothek ist
  416 KB groß. 300 Hindernisse bauen in 3,4 ms (Ziel unter 5 ms), also
  keine Kacheln.
* **Der Weg ist der streng kürzeste, nicht der nach Kantenmitten.** Der
  Vergleich mit dem kürzesten Weg im Sichtbarkeitsgraphen über 300
  Zufallswege (15 Kisten) zeigte, dass „fällt kaum auf“ nicht stimmte:
  A* über Kantenmitten mit Trichter lag im Mittel 1,7 %, im schlimmsten
  Fall **60 %** über dem kürzesten Weg -- die Figur ging sichtbar auf der
  falschen Seite um einen Tisch. Bessere Eintrittspunkte (nächster Punkt
  der Kante, Schnitt mit der Geraden zum Ziel) drückten das nur auf 24
  bzw. 17 %. Gebaut ist darum Polyanya, exakt und ohne Trichter; ein Weg
  quer über das Feld mit 300 Hindernissen kostet im Mittel 143 µs. Dazu
  braucht das Netz je Ecke ihren Fächer und ob sie am Rand liegt.
* **Neu planen, wenn die nächste Ecke nicht mehr sichtbar ist.** Achtzig
  Figuren durch eine Tür: ohne das hingen nach 120 s noch neun, vom
  Gedränge an eine Wand gedrückt, mit ihrer alten Ecke dahinter. Jetzt
  fragt jede Figur alle 0,25 s, ob sie ihre Ecke sieht, und sucht sonst
  neu; alle achtzig kommen in 23 s an.
* `NAV_AGENT_PATH` ist leer, solange die Figur keinen Weg geht (ruht,
  angekommen, unerreichbar, flieht geradeaus).
* Ein Fall „Gegenkurs“ in der Prüfsammlung blieb in der Gegenprobe (ORCA
  ohne Nachbarn) grün, weil die beiden auf verschiedenen Seiten um den
  Pfeiler gingen; er läuft jetzt auf derselben Geraden.
