# Navigation in freien Welten: das Modul nav

Ein Kellner, der zwischen Tischen hindurch zur Küche geht, ohne an einer
Ecke hängen zu bleiben; zwanzig Gäste, die einander ausweichen, statt
ineinander zu laufen; eine Wache, die prüft, ob sie den Dieb über die
Theke hinweg sieht. `nav` rechnet das für eine 2D-Welt ohne Kästchen:
ein **Navigationsnetz** aus Umriss und Hindernissen, den **kürzesten Weg**
darauf, **Sichtlinien** und **Figuren**, die ihrem Weg folgen und einander
ausweichen. Gezeichnet wird, was das Programm will. `nav` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die `IMPORT "nav"`
lädt, nicht Teil der Laufzeit.

Für Spielfelder aus Feldern (Schach, Rundenstrategie, Kerker in Kacheln)
passt [grid](modul-grid.md) besser; was eine Figur tun will, entscheidet
etwa [behavior](modul-behavior.md).

## Holen

```bash
dhrt paket suche navigation
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-nav/drachenhauch-modul-nav.zip --als nav
```

Das legt die Bibliothek für alle Systeme nach `pakete/nav/`. Selbst
bauen: `cargo build --release` in
[`rust/module/nav`](../rust/module/nav/README.md) und die Bibliothek neben
das Programm legen.

## Eine Welt

```basic
IMPORT "nav"
DIM n AS NAV = NAV_NEW(10)                    ' Figuren mit Radius 10
NAV_SET_RECT(n, 0, 0, 800, 600)               ' der Raum
NAV_ADD_RECT(n, 300, 200, 120, 60, FALSE)     ' Theke: sperrt, aber man sieht darüber
DIM tuer AS INTEGER = NAV_ADD_RECT(n, 600, 0, 20, 80)
NAV_ADD_CIRCLE(n, 150, 400, 30)               ' ein Tisch
DIM kellner AS INTEGER = NAV_AGENT_ADD(n, 50, 50, 10, 120)
NAV_AGENT_SET_TARGET(n, kellner, 700, 500)

SCREEN(800, 600, "nav")
WHILE NOT QUITREQUESTED()
    IF KEY_HIT(KEY_T) THEN NAV_SET_OBSTACLE_ACTIVE(n, tuer, NOT NAV_OBSTACLE_ACTIVE(n, tuer))
    NAV_UPDATE(n, DELTA())
    CLS(RGB(30, 30, 40))
    CIRCLE(NAV_AGENT_X(n, kellner), NAV_AGENT_Y(n, kellner), 10, RGB(240, 200, 60))
    FLIP()
WEND
```

Koordinaten sind die des Programms (meist Pixel), y nach unten wie auf dem
Schirm -- mit `CAMERA_SET` passt das ohne Umrechnung. Punktlisten gehen als
flaches `ARRAY OF FLOAT` hinüber und kommen so zurück:
`[x0, y0, x1, y1, …]`.

## Das Netz

`NAV_NEW(radius)` ist zunächst eine unbegrenzte Ebene; `NAV_SET_BOUNDS`
(ein Vieleck) oder `NAV_SET_RECT` geben ihr einen Umriss, außerhalb ist
nichts begehbar. Hindernisse sind Vielecke (`NAV_ADD_OBSTACLE`, auch
konkav), Rechtecke und Kreise; sie dürfen sich überlappen. Jedes bekommt
eine Nummer, mit der es sich entfernen oder ein- und ausschalten lässt
(`NAV_SET_OBSTACLE_ACTIVE`: die Tür geht auf).

**Der Radius:** Eine Figur ist ein Kreis, kein Punkt. Damit ihr
Mittelpunkt auf dem Netz bleiben darf, wächst jedes Hindernis beim Bau um
den Radius des Handles, Ecken als umschriebenes Achteck (die Figur streift
keine Wand), und der Umriss schrumpft um ihn. Ein Durchgang, der schmaler
ist als der Durchmesser, ist zu. Kleinere Figuren nutzen dasselbe Netz
(etwas vorsichtig an Wänden); für deutlich größere legt man ein zweites
Handle mit eigenem Radius und denselben Hindernissen an.

**Gebaut wird beim ersten Bedarf:** Jede Änderung an Umriss oder
Hindernissen macht das Netz alt, die nächste Frage baut es neu, und
Figuren suchen ihren Weg dann neu. `NAV_BUILD` wählt den Zeitpunkt selbst
(beim Laden einer Ebene). 300 Hindernisse bauen in rund 3 ms.
`NAV_TRIANGLES` gibt die begehbaren Dreiecke zum Zeichnen (6 Werte je
Dreieck).

## Wege

```basic
DIM weg AS ARRAY OF FLOAT = NAV_PATH(n, 50, 50, 700, 500)
IF LEN(weg) = 0 THEN PRINT "kein Weg"
DIM i AS INTEGER
FOR i = 0 TO LEN(weg) - 3 STEP 2
    LINEW(weg[i], weg[i + 1], weg[i + 2], weg[i + 3], 2, RGB(255, 255, 255))
NEXT
```

`NAV_PATH` liefert Start, die Ecken, an denen der Weg abknickt, und das
Ziel -- und zwar den **streng kürzesten** Weg auf dem Netz, gerade, wo
nichts im Weg steht, und dicht um die (aufgeblasenen) Ecken herum. Start
und Ziel neben dem Netz (in einer Wand) werden auf den nächsten begehbaren
Punkt gezogen. Führt kein Weg hin (anderer Raum, Tür zu), ist das Feld
leer; `NAV_PATH_TO_NEAREST` geht dann so nah heran, wie es geht.

## Fragen

| Frage | Antwort |
|---|---|
| `NAV_IS_WALKABLE` | darf ein Mittelpunkt hier stehen? |
| `NAV_NEAREST` | der nächste begehbare Punkt (der Punkt selbst, wenn er begehbar ist) |
| `NAV_RANDOM_POINT` | ein begehbarer Punkt, gleich verteilt über die Fläche, mit `x, y, r` in einem Kreis |
| `NAV_RAYCAST` mit `"walk"` | wie weit man geradeaus gehen kann |
| `NAV_RAYCAST` mit `"sight"`, `NAV_LINE_OF_SIGHT` | wie weit man sieht -- gegen die **echten** Umrisse, nicht die aufgeblasenen |

Hindernisse mit `blocks_sight = FALSE` lassen den Blick durch: Theke,
Zaun, Wasser. `NAV_SET_SEED` legt den Zufall fest (Zufallspunkte und
umherstreifende Figuren).

## Figuren

`NAV_AGENT_ADD(nav, x, y, radius, speed)` gibt eine Nummer (je Handle ab
1, nie wieder vergeben). Figuren sind keine eigenen Handles: Ausweichen
braucht alle zusammen. `NAV_UPDATE(nav, dt)` rechnet einen Schritt für
alle -- Weg folgen, einander ausweichen (ORCA, das Verfahren hinter RVO2:
jede Seite weicht zur Hälfte aus, so entsteht kein Tanz), auf dem Netz
bleiben. Wer seine nächste Ecke nicht mehr sieht, weil ihn das Gedränge
abgedrängt hat, sucht den Weg neu.

Was eine Figur tut:

| Befehl | Auftrag |
|---|---|
| `NAV_AGENT_SET_TARGET` | zu einem Ziel gehen, davor bremsen |
| `NAV_AGENT_WANDER` | in einem Kreis umherstreifen |
| `NAV_AGENT_FLEE` | vor einem Punkt fliehen, bis der Abstand erreicht ist |
| `NAV_AGENT_FOLLOW` | einer anderen Figur mit Abstand folgen |
| `NAV_AGENT_STOP` | stehen bleiben |

Und wie `NAV_UPDATE` mit ihr umgeht (`NAV_AGENT_SET_MODE`):

| Modus | Was geschieht | Wofür |
|---|---|---|
| `"move"` (Vorgabe) | Geschwindigkeit rechnen und die Figur bewegen | Gäste, Wachen, Tiere |
| `"steer"` | nur die Geschwindigkeit rechnen (`NAV_AGENT_VELOCITY`) | Figuren mit `physics2d`: das Programm gibt sie dem Körper und meldet die Lage mit `NAV_AGENT_SET_POS` zurück |
| `"obstacle"` | nichts bewegen, die anderen weichen aus und schieben nicht | die Spielfigur, ein sitzender Gast |

**Zustand** (`NAV_AGENT_STATE$`): `idle`, `moving`, `arrived`,
`unreachable` (kein Weg zum Ziel) oder `stuck` (seit 2 s kaum
vorangekommen). Das passt zu [behavior](modul-behavior.md): die Aktion
`do gehe_zu` endet mit `BEHAVIOR_SUCCEED`, sobald `arrived` kommt, und mit
`BEHAVIOR_FAIL` bei `unreachable` oder `stuck`.

**Zeichnen:** `NAV_AGENT_POSITIONS` gibt `[x, y, Winkel, …]` aller
Figuren in der Folge von `NAV_AGENT_IDS` -- ein Aufruf statt drei je
Figur. Der Winkel ist in Grad, 0 nach rechts, im Uhrzeigersinn auf dem
Schirm, wie bei `DRAW_IMAGE`.

## Befehle

| Befehl | Was es tut |
|---|---|
| `NAV_NEW(radius = 0.0)` | eine neue Welt; `radius` = Abstand der Figurenmitten zu Wänden |
| `NAV_FREE(nav)` | gibt die Welt frei |
| `NAV_SET_BOUNDS(nav, points)` | Umriss als Vieleck |
| `NAV_SET_RECT(nav, x, y, w, h)` | Umriss als Rechteck |
| `NAV_ADD_OBSTACLE(nav, points, blocks_sight = TRUE)` | Hindernis als Vieleck, liefert seine Nummer |
| `NAV_ADD_RECT(nav, x, y, w, h, blocks_sight = TRUE)` | Hindernis als Rechteck |
| `NAV_ADD_CIRCLE(nav, x, y, r, blocks_sight = TRUE)` | Hindernis als Kreis |
| `NAV_REMOVE_OBSTACLE(nav, obstacle)` | nimmt ein Hindernis weg |
| `NAV_SET_OBSTACLE_ACTIVE(nav, obstacle, active)` | schaltet ein Hindernis ein oder aus (Tür) |
| `NAV_OBSTACLE_ACTIVE(nav, obstacle)` | ist es eingeschaltet? |
| `NAV_BUILD(nav)` | baut das Netz jetzt |
| `NAV_TRIANGLES(nav)` | die begehbaren Dreiecke, 6 Werte je Dreieck |
| `NAV_TRIANGLE_COUNT(nav)` | wie viele es sind |
| `NAV_PATH(nav, x1, y1, x2, y2)` | der kürzeste Weg, leer ohne Weg |
| `NAV_PATH_TO_NEAREST(nav, x1, y1, x2, y2)` | der Weg so nah ans Ziel wie möglich |
| `NAV_PATH_LENGTH(path)` | die Länge eines Weges |
| `NAV_IS_WALKABLE(nav, x, y)` | ist der Punkt begehbar? |
| `NAV_NEAREST(nav, x, y)` | der nächste begehbare Punkt `[x, y]` |
| `NAV_RANDOM_POINT(nav, x = 0.0, y = 0.0, r = -1.0)` | ein zufälliger begehbarer Punkt, mit `r >= 0` im Kreis um `x, y`; leer, wenn dort keiner ist |
| `NAV_RAYCAST(nav, x1, y1, x2, y2, mode = "walk")` | der Punkt, an dem der Strahl auf eine Wand trifft (`"walk"`: Netz, `"sight"`: echte Umrisse), sonst das Ende |
| `NAV_LINE_OF_SIGHT(nav, x1, y1, x2, y2)` | sieht man von einem Punkt den anderen? |
| `NAV_SET_SEED(nav, seed)` | Keim für Zufallspunkte und Umherstreifen |
| `NAV_AGENT_ADD(nav, x, y, radius, speed)` | eine Figur, liefert ihre Nummer |
| `NAV_AGENT_REMOVE(nav, agent)` | nimmt eine Figur weg |
| `NAV_AGENT_COUNT(nav)` | wie viele Figuren |
| `NAV_AGENT_IDS(nav)` | ihre Nummern, aufsteigend |
| `NAV_AGENT_SET_TARGET(nav, agent, x, y)` | zum Ziel gehen |
| `NAV_AGENT_STOP(nav, agent)` | stehen bleiben |
| `NAV_AGENT_WANDER(nav, agent, x, y, r)` | im Kreis umherstreifen |
| `NAV_AGENT_FLEE(nav, agent, x, y, distance)` | fliehen, bis `distance` erreicht ist |
| `NAV_AGENT_FOLLOW(nav, agent, other, distance)` | einer anderen Figur folgen |
| `NAV_AGENT_SET_MODE(nav, agent, mode)` | `"move"`, `"steer"` oder `"obstacle"` |
| `NAV_AGENT_SET_SPEED(nav, agent, speed)` | neue Höchstgeschwindigkeit |
| `NAV_AGENT_SET_POS(nav, agent, x, y)` | an eine Stelle setzen |
| `NAV_UPDATE(nav, dt)` | ein Schritt für alle Figuren nach `dt` Sekunden |
| `NAV_AGENT_X(nav, agent)`, `NAV_AGENT_Y(nav, agent)` | wo die Figur steht |
| `NAV_AGENT_ANGLE(nav, agent)` | wohin sie schaut, in Grad |
| `NAV_AGENT_VELOCITY(nav, agent)` | ihre Geschwindigkeit `[vx, vy]` |
| `NAV_AGENT_STATE$(nav, agent)` | `idle`, `moving`, `arrived`, `unreachable` oder `stuck` |
| `NAV_AGENT_PATH(nav, agent)` | ihre Lage und die Ecken, die noch kommen; leer ohne Weg |
| `NAV_AGENT_POSITIONS(nav)` | `[x, y, Winkel, …]` aller Figuren |

## Gleich auf jedem System

Dieselben Eingaben ergeben auf jedem System dieselben Wege und
Bewegungen: gerechnet wird durchweg mit doppelter Genauigkeit, in fester
Reihenfolge und ohne Fäden; erst bekommen alle Figuren ihre neue
Geschwindigkeit, dann bewegen sich alle. Ein Testlauf mit `DHRT_FRAMES`
ergibt darum jedes Mal dasselbe Bild.

## Grenzen

Nur 2D: ein Netz mit Höhen, Treppen und Rampen für `g3d`-Welten ist
nicht drin. Flächen mit Kosten (Sumpf, Straße) und Schwärme kommen in
einer späteren Stufe, ebenso Sprünge und Teleporter. Das Netz wird bei
jeder Änderung ganz neu gebaut -- bei einigen hundert Hindernissen sind das
wenige Millisekunden, für riesige, ständig veränderte Welten wäre das zu
viel. Ausweichen sieht die Nachbarn bis eine Sekunde voraus, höchstens
zwölf je Figur.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`NAV_ADD_OBSTACLE: das Vieleck schneidet sich selbst`,
`NAV_AGENT_X: keine Figur 12 in diesem NAV`,
`NAV_ADD_RECT: w und h muessen > 0 sein, nicht 0 und 5`. Kein Weg ist
kein Fehler (leeres Feld, Zustand `unreachable`). Eine freigegebene Welt
meldet sich wie jedes Handle („das NAV-Handle 0 wurde mit NAV_FREE
freigegeben“).

Beispiel: [examples/gaststube](../examples/gaststube/LIESMICH.md). Der
Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-nav.md](intern/entwurf-modul-nav.md).
