# Jump-and-Run-Spiele: das Modul hop

Laufen, springen, Schrägen hinauf, auf Plattformen mitfahren, Gegnern auf den
Kopf springen: `hop` rechnet die Welt eines Jump-and-Runs und meldet, was
darin geschieht. Figur, Gegner, Dinge und Level stehen in einer kleinen Textdatei, Karten kommen auf Wunsch aus
Tiled. Zeichnen und Töne übernimmt das Programm. `hop` ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die `IMPORT "hop"`
lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche jump
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-hop/drachenhauch-modul-hop.zip --als hop
```

Das legt die Bibliothek für alle Systeme nach `pakete/hop/`. Selbst bauen:
`cargo build --release` in [`rust/module/hop`](../rust/module/hop/README.md)
und die Bibliothek neben das Programm legen.

## Das erste Level

Als `wald.hop` neben dem Programm:

```text
hero
  jump_height 56

item licht
  size 8 8
  gives licht

level waldrand "Am Waldrand"
  o = licht
  map
    ..............................
    ..........o.o.................
    .........=====........o.......
    ................/##\..........
    .@............./####\.......>.
    ##############################
```

Das ganze Spiel dazu:

```basic
IMPORT "hop"
IMPORT "hop/view.dh"
DIM h AS HOP = HOP_LOAD("wald.hop")
HOP_LEVEL_START(h, "waldrand")
SCREEN(480, 270, HOP_LEVEL_TITLE$(h), 2)
DIM v AS HopView = NEW HopView(h, 480, 270)
DIM e AS STRING
WHILE NOT QUITREQUESTED()
    v.Control()
    HOP_STEP(h, DELTA())
    e = HOP_NEXT$(h)
    WHILE e <> ""
        IF e = "dead" THEN HOP_RESPAWN(h)
        e = HOP_NEXT$(h)
    WEND
    v.Draw()
    TEXT(8, 8, STR$(HOP_COUNT(h, "licht")), RGB(255, 255, 255))
    FLIP()
WEND
```

`HopView` kommt mit dem Modul und zeichnet alles als einfache Formen. `Control`
liest Pfeile oder WASD, die Leertaste und das Gamepad; bei zwei Spielern steuert
`Control(0)` mit WASD, `Control(1)` mit den Pfeilen. X schießt, wenn die Figur das kann. Hält man beide Richtungen, gilt
die neue: So lenkt man im Sprung schnell um. Eine Marke mit dem eigenen Wert
`text = "..."` ist ein Schild. Eigene Bilder und Farben kommen Stück für Stück dazu:

```basic
v.SetImage("hero", LOADIMAGE("heldin.png"), 4)
v.SetImage("licht", LOADIMAGE("licht.png"))
v.SetTile("#", LOADIMAGE("erde.png"))
v.SetColor("sky", RGB(90, 160, 220))
```

`SetTileset(bild)` nimmt das Tileset einer Karte aus Tiled, `ShowBoxes(TRUE)`
zeigt die Trefferrechtecke.

### Wetter und Hintergrund

Regen, Schnee, Laub und Nebel stehen im Level, und `HopView` zeichnet sie:

```text
level schlucht
  weather = "snow"
  weather_wind = -20
  fog = 0.3
```

`weather` ist `"rain"`, `"snow"` oder `"leaves"`. `weather_amount` sagt, wie viel davon
(Vorgabe 1), `weather_wind`, wohin es weht, in Pixeln je Sekunde. `fog` geht von 0 bis 1
und verdeckt zuerst, was fern ist. Unter einem Dach regnet es nicht. Die Figur spürt vom
Wetter nichts: Dafür gibt es [glatten Boden](#glatter-boden) und Marken mit `wind`.

Aus dem Programm geht es auch, und dazu ein Hintergrund, der sich langsamer bewegt als
das Level (0 steht still, 1 geht mit). Was zuerst kommt, ist am weitesten weg:

```basic
v.AddBackground(LOADIMAGE("berge.png"), 0.2)
v.AddHills(RGB(34, 40, 78), 0.4, 80)
v.SetWeather("rain", 1.5, -60)
v.SetFog(0.5)
```

Wer selbst zeichnet, nimmt nur das Wetter: `Behind` nach dem Hintergrund, `Front` nach
der Welt, beides ohne Kamera. Die Zahlen sind die Ecke der Kamera und der Teil des Bilds.

```basic
DIM wetter AS HopWeather = NEW HopWeather(h)
wetter.Behind(kx, ky, 0, 0, 480, 270)
wetter.Front(kx, ky, 0, 0, 480, 270)
```

### Selbst zeichnen

```basic
HOP_CAMERA_SET(h, 480, 270)
CAMERA_SET(INT(HOP_CAMERA_X(h)), INT(HOP_CAMERA_Y(h)))
' 30 x 17 Kacheln zu 16 Pixeln
DIM t AS ARRAY OF INTEGER = HOP_TILES(h, 0, 0, 30, 17)
FOR i = 0 TO LEN(t) - 1
    IF t[i] <> 0 THEN DRAWIMAGE(erde, (i MOD 30) * 16, (i \ 30) * 16)
NEXT
FOR EACH i IN HOP_THINGS(h)
    CIRCLE(HOP_THING_X(h, i), HOP_THING_Y(h, i) - 4, 4, RGB(255, 220, 130))
NEXT
DRAWIMAGE(heldin, HOP_X(h) - 8, HOP_Y(h) - 24)
CAMERA_RESET()
```

`HOP_X` und `HOP_Y` nennen die **Mitte der Füße**. So passt ein Bild jeder
Größe, ohne dass man das Trefferrechteck kennt.

Ein vollständiges Spiel mit sechs Leveln, Gegnern, Parallaxe und Tönen ist
[`examples/laternenwald`](../examples/laternenwald/LIESMICH.md).

## Level malen

Mit dem Modul kommt auch ein Editor:

```bash
dhrt run pakete/hop/editor.dh -- wald.hop
```

Links malt man, was rechts ausgewählt ist, mit der rechten Maustaste löscht man. `F5`
probiert das Level aus, mit Umschalt ab der Maus.

| Bedienung | Was sie tut |
|---|---|
| Umschalt + Ziehen | füllt ein Rechteck, rechts leert es |
| Strg + Klick | nimmt auf, was dort liegt |
| Rand ziehen | macht das Level größer oder kleiner |
| Mausrad, Pfeile, mittlere Taste | zoomen, rollen, verschieben |
| Strg + Z, Strg + Y, Strg + S | zurück, wieder, speichern |
| Bild auf, Bild ab, `+` oben | anderes Level, neues Level |

Der Editor ändert nur die Karte und ergänzt die Zeichen, die ein Level braucht (`o = licht`).
Figur, Gegner und Dinge schreibt man weiter in der Datei; speichert man sie, zeigt der Editor
sie gleich an. Was `hop` nicht lesen kann, etwa ein Level ohne Start, macht er nicht mit.
Fehlt die Datei noch, legt er sie beim Speichern an.

## Die Datei

Ohne Einzug steht, worum es geht, darunter eingerückt die Zeilen dazu. `//`
beginnt einen Kommentar (nicht in einer Karte, dort ist `/` eine Schräge).
Längen zählen Pixel, Geschwindigkeiten Pixel je Sekunde, Zeiten
Millisekunden.

| Kopf | Was es ist | Zeilen darunter |
|---|---|---|
| `tile 16` | Seite einer Kachel, gerade, 4 bis 256 | keine |
| `hero` | die Figur | siehe unten |
| `item name` | etwas zum Einsammeln | `size b h`, `gives zähler [menge]`, `heals n`, `safe ms`, `boost wert zahl [ms]`, `boost wert zahl hit`, `ride`, `back ms` |
| `mark name` | eine Stelle, die meldet, wenn die Figur sie betritt | `size b h`, `checkpoint`, `air`, `bounce px`, `launch x [y]`, `wind x y`, `opens tür [ms]`, `toggles tür`, `holds tür [ms]`, `leads marke [richtung] [ms]`, `cannon x y [ms]` |
| `platform name` | eine Plattform | `size b h`, `move x y`, `loop`, `time ms`, `wait ms`, `bridge`, `grip x`, `blink ms [ms] [ms]`, `falls ms`, `back ms`, `tilt [grad] [ms]` |
| `enemy name` | ein Gegner | siehe unten |
| `shot name` | ein Schuss | `size b h`, `speed`, `gravity`, `damage`, `time ms`, `aim`, `friendly` |
| `door name` | eine Tür | `size b h`, `key zähler [menge]`, `open`, `grip x` |
| `block name` | ein Block, der brechen kann | `size b h`, `head`, `hit`, `step ms`, `bridge`, `grip x`, `drops name`, `back ms` |
| `crate name` | eine Kiste zum Schieben und Werfen | `size b h`, `heavy`, `grip x` |
| `rope name` | ein Seil zum Schwingen | `length px` |
| `level name "Titel"` | ein Level | `zeichen = name`, eigene Werte, `room`, `secret`, `loop`, `scroll x [y]`, `flood`, `wheel`, `map` |
| `world name "Titel"` | eine Weltkarte über den Leveln (siehe [Weltkarte](#weltkarte)) | `zeichen = level`, `map` |

Eine Plattform fährt um `move` hin und in derselben Zeit zurück und wartet an
beiden Enden `wait`. Jede weitere Zeile `move` setzt den Weg fort, `time` gilt
für den ganzen. Mit `loop` fährt sie vom letzten Punkt geradewegs zum Anfang,
statt umzukehren. Mit `bridge` springt man von unten hindurch.

Mit `blink 2000 1000` ist sie zwei Sekunden fest und eine durchlässig, immer im
Wechsel, auch während sie fährt. Eine dritte Zahl lässt sie so viel später
anfangen. Zwei Plattformen wechseln sich damit ab:

```text
platform rot
  blink 1500 1500
platform blau
  blink 1500 1500 1500
```

Steht jemand darin, wird sie erst fest, wenn er draußen ist. Solange man
hindurchkommt, ist ihr Zustand `open`; `HOP_THING_GET(h, i, "left")` sagt, in
wie vielen Millisekunden sie wechselt.

Mit `falls 400` fällt sie 0,4 Sekunden, nachdem jemand sie betreten hat, samt allem, was
daraufsteht. Am Boden zerbricht sie (`break`). Zwei Sekunden später ist sie wieder da,
`back` ändert das. Wem sie auf den Kopf fällt, der ist platt, außer mit `bridge`. Solange sie wackelt oder fällt, ist ihr Zustand `on`.

```text
platform ast
  bridge
  falls 400
  back 3000
```

Jedes Ding trägt auch eigene Werte (`farbe = "gelb"`), die `HOP_THING_GET` liest und
`HOP_THING_SET` ändert. Bei einem Level liest sie `HOP_LEVEL_GET`; ihr Name hat dort
mindestens zwei Zeichen (`musik = "wald.ogg"`).

### Die Figur

Alles hat eine Vorgabe; eine Figur ganz ohne Zeilen läuft und springt sofort.

| Wert | Vorgabe | Bedeutung |
|---|---|---|
| `size b h` | 12 22 | Trefferrechteck |
| `speed`, `run` | 150, 0 | laufen und rennen (0 = kann sie nicht) |
| `accel`, `brake`, `air` | 1200, 1600, 0.7 | beschleunigen, bremsen, Anteil davon in der Luft: Je mehr, desto schneller lenkt sie im Sprung um |
| `momentum` | 0 | so schnell wird sie bergab (0 = nicht schneller als sonst) |
| `jump_height`, `jump_time` | 56, 340 | so hoch springt sie, nach so vielen ms ist sie oben |
| `cut` | 3 | lässt man die Taste los, zieht die Schwerkraft im Steigen so viel stärker |
| `fall`, `max_fall` | 1.4, 420 | so viel schneller fällt sie als sie steigt, höchstens |
| `coyote`, `buffer` | 90, 110 | Gnadenfrist nach der Kante und vor der Landung |
| `air_jumps` | 0 | Sprünge in der Luft |
| `glide` | 0 | so schnell sinkt sie, solange Springen gehalten ist (0 = gleitet nicht) |
| `pound` | 0 | so schnell stampft sie, wenn man in der Luft Runter drückt (0 = kann sie nicht) |
| `wall_slide`, `wall_jump` | 0, 0 | an der Wand rutschen, sich abstoßen |
| `ledge` | 0 | hält sich an Kanten fest und braucht so viele ms, sich hochzuziehen |
| `dash`, `dash_time` | 0, 140 | Sprint in eine Richtung, einmal je Bodenkontakt |
| `duck` | 0 | Höhe, wenn sie sich duckt |
| `roll`, `spin` | 0, 0 | Höhe, wenn sie rollt, und so schnell saust sie aufgeladen los (0 = kann sie nicht) |
| `grow` | 0 | so viele Pixel ist sie größer als sonst |
| `climb`, `swim` | 80, 100 | klettern (0 = weder an Leitern noch an Seilen), schwimmen |
| `breath` | 0 | so viele ms reicht die Luft unter Wasser (0 = ewig) |
| `push` | 50 | schiebt Kisten so schnell, höchstens 120 (0 = kann sie nicht) |
| `belt` | 60 | Tempo der Laufbänder |
| `grip` | 0 | so gut hält sie mindestens, auch auf Eis (1 = rutscht nie) |
| `health`, `safe` | 1, 1000 | Leben und sichere Zeit nach einem Treffer |
| `shoot schuss ms [zähler]` | | womit sie schießt, die Pause danach und was jeder Schuss kostet |
| `scatter gegenstand [anzahl]` | | ein Treffer kostet statt Leben, was sie davon gesammelt hat; höchstens so viele (32) fliegen umher |
| `hook seil [px]` | | ein Enterhaken mit diesem Seil, der so weit reicht (160) |

Man schreibt die **Sprunghöhe** und nicht Kraft und Schwerkraft: ob sie über
drei Kacheln kommt, steht in der Datei. `HOP_SET` ändert einen Wert im
Spiel.

Mit `breath` wird beim Tauchen die Luft knapp. Ist sie weg, kostet jede Sekunde ein
Leben (`drown`). Kopf aus dem Wasser oder eine Marke mit `air`, etwa Luftblasen, und
sie atmet wieder. `HOP_GET(h, "breath_left")` sagt, wie viel noch da ist.

### Was Gegenstände geben

`boost` ändert einen Wert der Figur: `1` ersetzt ihn, `+60` legt etwas drauf. Mit
einer Zeit dahinter gilt es nur so lange, sonst für immer. `heals` gibt Leben zurück,
`safe` schützt eine Weile vor Treffern, und mit `back` kommt der Gegenstand wieder.

```text
item feder
  boost air_jumps 1
item beere
  boost speed +60 6000
  back 9000
item herz
  heals 1
```

Ein `boost` hilft allen Spielern. Denselben noch einmal zu holen, verlängert ihn nur.
`HOP_BOOST_LEFT(h, "speed")` sagt, wie lange er noch wirkt; klingt er ab, kommt das
Ereignis `fade`. Er endet auch, wenn alle neu anfangen.

Mit `hit` statt einer Zeit gilt er bis zum nächsten Treffer, und der kostet dann kein
Leben. Das passt zu `grow`: Die Figur wächst, sobald über ihr Platz ist, und schrumpft,
wenn sie etwas abbekommt.

```text
item trank
  boost grow 12 hit
```

### Ringe verlieren

```text
hero
  health 1
  scatter ring
item ring
  gives rings
```

Mit `scatter` kostet ein Treffer kein Leben, solange die Figur etwas von dem Zähler hat,
den der Gegenstand gibt. Der Zähler ist danach leer, und was er war, fliegt als solche
Gegenstände aus ihr heraus, höchstens 32 (oder die Zahl hinter dem Namen, 0 = keiner).
Sie springen über den Boden, und nach einer Dreiviertelsekunde kann die Figur sie wieder
einsammeln. Nach gut vier Sekunden sind sie weg; in der letzten anderthalben flackern
sie in der Zeichenhilfe, und `HOP_THING_GET(h, i, "left")` sagt, wie lange sie noch
bleiben. Nach `hurt` kommt das Ereignis `scatter`. Hat sie nichts, kostet der Treffer
Leben wie sonst, und ein `boost` bis zum Treffer fängt ihn vorher ab. In einen Spielstand
kommen die verlorenen nicht.

Eine Figur mit `ledge` hält sich fest, wenn sie im Fallen gegen eine Wand
drückt und ihr Kopf die Kante erreicht. Springen oder Hoch zieht sie hinauf,
Runter lässt los.

### Enterhaken

```text
hero
  hook ranke 200
rope ranke
```

`HOP_HOOK(h, dx, dy)` wirft den Haken in diese Richtung. Er greift in die erste feste
Kachel, die er in Reichweite trifft, aber nur über ihrer Hand und nur, solange sie in der
Luft ist (nicht am Seil, nicht im Wasser). Dann hängt sie an einem Seil der Art, die `hook`
nennt, und schwingt wie an jedem anderen: Laufen gibt Schwung, hoch und runter klettert,
Springen lässt los (Ereignisse `hook` und `jump`). Sobald niemand mehr daran hängt, ist
das Seil weg; in den Spielstand kommt es nicht. `HOP_HOOK` liefert, ob er griff.

```basic
IF KEY_HIT(KEY_Z) THEN HOP_HOOK(h, HOP_FACING(h), -2)
```

### Reittiere

```text
item pferd
  size 24 16
  ride
  boost speed 260
  boost jump_height +30
  back 5000
```

Ein Gegenstand mit `ride` wird nicht eingesammelt, er trägt die Figur: Wer ihn berührt,
steigt auf (Ereignis `mount`), wenn über ihm Platz für beide ist. Dann steht sie auf ihm,
ist um ihn größer, und seine `boost`-Zeilen gelten für sie, für sie allein und ohne Zeit,
bis sie absteigt. Ducken, Rollen, Klettern, Seile und Kisten gehen nicht, solange sie
reitet.

Einen Treffer fängt das Reittier ab: Die Figur verliert kein Leben, wird zurückgestoßen,
ist eine Weile sicher, und das Tier läuft davon (`dismount`); mit `back` steht es später
wieder an seinem Platz. So auch, wenn sie stirbt, durch eine Röhre geht oder versetzt
wird. `HOP_DISMOUNT(h)` setzt sie ab, das Tier bleibt dann stehen; aufsteigen kann sie
wieder, sobald sie es einmal losgelassen hat.

`HOP_GET(h, "mount")` nennt das Reittier (-1 = keins), `width` und `height` die Figur
ohne es, `HOP_Y` die Höhe ihrer Füße auf ihm. Das Tier geht unter ihr mit und schaut,
wohin sie schaut (`HOP_THING_FACING`); sein Zustand ist `carried`.

### Gegner

Ein Gegner hat denselben Körper wie die Figur: Er läuft Schrägen hinauf,
fährt auf Plattformen mit und kennt alle ihre Werte (`speed`, `jump_height`,
`health` …), mit eigenen Vorgaben (40, 32, 1). Was er will, sagen diese
Zeilen, beliebig kombiniert:

| Zeile | Was er tut |
|---|---|
| `walk` | läuft und dreht an Wänden um |
| `edge` | dreht auch an Kanten um |
| `bump` | dreht auch an anderen Gegnern am Boden um; jagt er, bleibt er hinter ihnen stehen |
| `crawl` | kriecht an Boden, Wänden und Decken entlang, auch um Ecken; mit `edge` bleibt er auf seiner Seite |
| `hop ms` | springt so oft; ohne `walk` kommt er nur im Sprung voran |
| `chase px` | läuft auf die Figur zu, wenn sie so nah ist |
| `fly` | fliegt, mit `move x y`, `loop`, `time ms`, `wait ms` wie eine Plattform |
| `wave px [ms]` | schwebt dabei auf und ab |
| `shoot schuss ms [anzahl]` | schießt so oft, wenn die Figur höchstens 20 Kacheln weit weg ist; mehrere Schüsse sind ein Fächer, 18 ein Ring |
| `calls name ms [anzahl]` | ruft so oft einen anderen Gegner, solange davon weniger als `anzahl` (3) da sind |
| `phase name n` | wird zu einem anderen Gegner, sobald er nur noch `n` Leben hat, siehe [Bosse](#bosse) |
| `stomp n` | ein Sprung auf den Kopf kostet ihn so viel Leben (1); bei 0 tut er der Figur weh |
| `shell tempo [ms] [wände]` | ein Sprung auf den Kopf schickt ihn stattdessen in seinen Panzer, für so lange (5000); nicht mit `fly` |
| `damage n` | eine Berührung kostet die Figur so viel (1); bei 0 meldet er nur `enter` |
| `drops name`, `back ms` | lässt etwas fallen; kommt nach so langer Zeit wieder |
| `free` | das Programm lenkt ihn |

```text
enemy frosch
  size 14 12
  speed 70
  hop 900
  edge

shot dorn
  aim

enemy distel
  shoot dorn 1700
  stomp 0
```

Einen Panzer tritt weg, wer dagegenläuft oder daraufspringt. Er rutscht mit diesem
Tempo los, trifft Gegner, bricht Blöcke mit `hit` und kehrt an Wänden um, so oft wie angegeben (2). An der nächsten
bleibt er liegen. Der Figur tut er weh, wenn er auf sie zukommt; ein Sprung darauf hält
ihn an.

Ein Gegner mit `crawl` fängt am Boden an. Steht er im Level in der Luft, hängt er an der
Decke über sich oder an der Wand daneben, sofern sie höchstens eine Kachel entfernt ist.
Mit `chase` lässt er sich von der Decke auf die Figur fallen. Ein Treffer wirft ihn
herunter. Sein Platz im Level dreht sich nicht mit, am besten ist er also so breit wie
hoch. Das Bild dreht man um `angle` Grad:

```basic
DRAW_IMAGE(kaefer, x, y, angle_deg: HOP_THING_GET(h, i, "angle"), flip_x: HOP_THING_FACING(h, i) < 0)
```

Einen Gegner mit `free` lenkt `HOP_THING_SET_INPUT`, wie `HOP_SET_INPUT` die
Figur. So entsteht ein Gegner mit eigenen Regeln, auf Wunsch mit dem Modul
[`behavior`](modul-behavior.md):

```basic
DIM boss AS INTEGER = HOP_THINGS(h, "boss")[0]
' Er kommt näher und springt, wenn die Figur in der Luft ist.
HOP_THING_SET_INPUT(h, boss, SGN(HOP_X(h) - HOP_THING_X(h, boss)), 0, NOT HOP_ON_GROUND(h))
```

### Bosse

```text
enemy kroete
  size 28 24
  health 6
  hop 1000
  boss = "Der Muehlenwirt"
  phase spucker 4
  drops schluessel

enemy spucker
  size 28 24
  shoot blase 1800 3
  phase flitzer 2

enemy flitzer
  size 22 19
  speed 115
  hop 700
  calls frosch 1800 2

shot blase
  aim
```

Jede Phase ist ein Gegner mit eigenen Zeilen. Hat die Kröte nur noch vier Leben, wird
sie zum `spucker`, bei zwei zum `flitzer`. Leben und Platz im Level behält sie. Was sie
fallen lässt und ob sie wiederkommt, steht bei ihrer ersten Form. Nach jedem Wechsel
trifft sie eine Sekunde lang nichts, und sie tut auch niemandem weh. Es kommt das Ereignis
`phase`, und `HOP_THING_KIND$` nennt die neue Form. `HOP_THINGS(h, "kroete")` findet sie
in jeder Phase. Fängt die Figur neu an, fängt auch der Kampf von vorn an.

Ein Gegner mit dem eigenen Wert `boss` bekommt von `HopView` einen Lebensbalken mit diesem
Namen, solange man ihn sieht. Wer selbst zeichnet, nimmt `health` und `max_health` aus
`HOP_THING_GET`. Bilder gibt man jeder Form einzeln (`v.SetImage("spucker", ...)`).

### Tore

Eine Marke mit `leads` bringt die Figur zu einer anderen. Führt sie zu ihrem eigenen
Namen, verbindet sie alle Tore dieser Art der Reihe nach, bei zweien also hin und
zurück. Mit `up` oder `down` dahinter geht es erst weiter, wenn man davorsteht und in
diese Richtung drückt, wie bei einer Haustür oder einem Rohr; mit `left` oder `right`
drückt man gegen eine Röhre in der Wand. Wer angekommen ist, lässt die Richtung erst
los, bevor es wieder hineingeht.

```text
mark tunnel
  size 16 24
  leads tunnel up
mark falle
  leads keller
mark keller
```

Eine Zeit dahinter macht aus dem Tor eine Röhre: `leads keller down 600` zieht die Figur
hinein (Ereignis `pipe`, Zustand `pipe`), und erst 600 Millisekunden später kommt sie am
anderen Ende heraus (`warp`). Unterwegs trifft sie nichts.

### Kanonen

```text
mark kanone
  size 24 24
  cannon 300 -420
mark spaetzuender
  cannon 0 -600 1500
```

Eine Marke mit `cannon x y` nimmt die Figur auf, wenn sie hineingerät: Sie steht dann
in ihrer Mitte, unsichtbar (Zustand `cannon`), und nichts trifft sie. Auf Sprung schießt
die Kanone sie hinaus, so viele Pixel je Sekunde nach rechts und unten (Ereignis
`fire`); mit einer Zeit dahinter von selbst nach so vielen Millisekunden. Wer mit
gedrücktem Sprung hineinfällt, lässt ihn erst los. Wie das Rohr aussieht und wohin es
zeigt, malt das Programm; die Zeichenhilfe lässt nur die Figur verschwinden.

### Türen, Schalter, Blöcke, Kisten, Seile

Eine Marke öffnet eine Tür beim Betreten (`opens`), schaltet sie jedes Mal um
(`toggles`) oder hält sie offen, solange jemand daraufsteht (`holds`, auch ein
Gegner oder eine Kiste). Eine Tür mit `key` nimmt sich den Schlüssel beim Berühren. Keine Tür
geht auf jemanden zu.

Mit einer Zeit geht ein Schalter von selbst zurück: `opens gitter 5000` nach fünf
Sekunden, `holds gitter 5000` fünf Sekunden, nachdem der Letzte herunter ist. Wer noch
einmal daraufgeht, hat wieder die volle Zeit. Wie viel davon übrig ist, sagt
`HOP_THING_GET(h, i, "left")`. Ist die Tür anfangs offen (`open`), schließt der Schalter sie,
und flach hingelegt wird sie zur Brücke auf Zeit:

```text
mark glocke
  opens lichtsteg 5000
door lichtsteg
  size 48 6
  open
```

```text
item schluessel
  gives schluessel
door tor
  size 8 32
  key schluessel
mark hebel
  opens gitter
door gitter
```

Ein Block bricht, wenn die Figur von unten dagegenspringt (`head`), wenn ein
Hieb, ein eigener Schuss oder ein Stampfen ihn trifft (`hit`) oder eine Weile, nachdem sie
ihn betreten hat (`step`). Eine Marke mit `bounce 100` wirft die Figur 100
Pixel hoch, eine mit `launch` stößt sie an (siehe [Schwung und Rollen](#schwung-und-rollen)),
eine mit `wind 0 -120` trägt sie nach oben.

Eine Kiste (`crate`) schiebt die Figur vor sich her, auch mehrere auf einmal.
Kisten fallen, fahren auf Plattformen mit, lassen sich stapeln und tragen, wer
daraufsteht. Eine Schräge gehen sie nicht hinauf. Wem eine auf den Kopf fällt,
der ist platt. Fällt eine aus dem Level, liegt sie nach einer Sekunde wieder an
ihrem Platz, und mit `HOP_RESPAWN` tun das alle: Ein verschobenes Rätsel fängt
so von vorn an.

```text
crate stein
mark platte
  size 16 4
  holds tor
```

Aufheben kann die Figur eine Kiste auch, außer sie ist `heavy`. Über dem Kopf
hält sie niemanden auf, aber die Figur ist um sie größer, klettert nicht und
greift kein Seil. Eine geworfene Kiste trifft Gegner und bricht Blöcke wie ein
Hieb. Welche Taste das tut, entscheidet das Programm:

```basic
IF KEY_HIT(KEY_X) THEN
    IF HOP_CARRIED(h) >= 0 THEN HOP_THROW(h) ELSE HOP_LIFT(h)
END IF
```

Ein Seil (`rope`) hängt von der Oberkante seiner Kachel herab. Wer es in der
Luft berührt, hält sich fest und nimmt den Schwung mit. Links und rechts holen
Schwung, Hoch und Runter klettern, Springen lässt im Flug los, Runter und
Springen lässt fallen. An jedem Seil ist Platz für einen. `HOP_THING_X` und
`HOP_THING_Y` nennen sein Ende, der Haken steht in `top_x` und `top_y`:

```basic
LINE(HOP_THING_GET(h, i, "top_x"), HOP_THING_GET(h, i, "top_y"), HOP_THING_X(h, i), HOP_THING_Y(h, i), RGB(104, 158, 100))
```

### Die Karte

`.` ist leer, `@` der Start der Figur, `#` fest, `/` und `\` Schrägen, `=`
zum Durchspringen, `H` Leiter, `~` Wasser, `^` Stacheln, `>` Ziel. Alles
andere bekommt im Level ein eigenes Zeichen:

| Kachelart | Was sie tut |
|---|---|
| `slope_up_low`, `slope_up_high` | flache Schräge nach rechts hinauf, zwei Kacheln |
| `slope_down_high`, `slope_down_low` | flache Schräge nach rechts hinunter |
| `slope_up_flat1` bis `slope_up_flat4` | noch flacher hinauf, über vier Kacheln (1 = die unterste) |
| `slope_down_flat4` bis `slope_down_flat1` | ebenso hinunter |
| `steep_up_low`, `steep_up_high` | steil nach rechts hinauf, zwei Kacheln übereinander; zu steil zum Hinaufgehen, wer darauf steht, rutscht hinunter (außer mit `grip`) |
| `steep_down_high`, `steep_down_low` | ebenso nach rechts hinunter |
| `bridge_up`, `bridge_down` | Schräge zum Durchspringen |
| `ice` | rutschig, wie `solid grip 0.12` |
| `belt_left`, `belt_right` | Laufband |

Die Ränder links und rechts sind zu, unten fällt man
hinaus. Ein Ding im Becken steht im Wasser.

### Steigendes Wasser

```text
level brunnen
  flood 20 4 30000
  map
    ...
```

`flood zeile` setzt einen Wasserspiegel über das ganze Level: Unter der Oberkante dieser
Reihe ist jede leere Kachel Wasser, mit allem, was `~` tut (schwimmen, `splash`, `breath`).
`flood zeile ziel ms` lässt ihn in so vielen Millisekunden bis zur Reihe `ziel` steigen oder
fallen; dann bleibt er stehen. Mit `loop` dahinter geht er immer hin und her, wie Ebbe und
Flut. Gezählt wird in Kachelreihen ab 0.

Im Programm sagt `HOP_WATER_Y(h)`, wo der Spiegel gerade steht (in Pixeln), und
`HOP_WATER_SET(h, y, ms)` lässt ihn dorthin gehen, etwa wenn ein Schalter das Becken
leert. Die Unterkante des Levels (`HOP_LEVEL_HEIGHT`) heißt: kein Wasser. Beim
Neuanfang (`HOP_RESPAWN`, `HOP_RESTORE`) steht das Wasser wieder, wie `flood` es sagt;
wer es dann anders will, setzt es danach. `HOP_TILE$` bleibt `empty`, und die
Zeichenhilfe malt das Wasser über die leeren Kacheln.

### Geheime Räume

```text
level hoehle
  secret 12 3 6 2
  secret 16 5 2 3
```

`secret spalte zeile breite höhe` verdeckt einen Teil der Karte, gezählt in Kacheln ab 0.
Er sieht aus wie Erde, bis jemand hineingeht; dann kommt das Ereignis `secret`, und die Wand
davor verblasst. Den Raum selbst malt man in die Karte, wie er ist, mit einem Eingang.
Rechtecke, die aneinanderstoßen, sind ein Raum, auch um die Ecke.

`HOP_SECRETS(h)` zählt die Räume des Levels, `HOP_SECRETS(h, TRUE)` die gefundenen. Gefunden
bleiben sie auch nach einem Neuanfang und im Spielstand, bis das Level von vorn beginnt. Der
Editor zeigt sie durchscheinend. Wer selbst zeichnet, fragt `HOP_COVER`, wie dicht eine Kachel
verdeckt ist.

### Glatter Boden

`grip` hinter einer Kachelart sagt, wie gut es darauf hält, von 1 (fest) bis 0
(spiegelglatt). `platform`, `door`, `block` und `crate` haben dafür eine eigene Zeile:

```text
platform scholle
  grip 0.1

level see
  e = slope_down grip 0.12
  m = solid grip 0.4
```

Je weniger Halt, desto langsamer kommt die Figur in Gang und desto weiter rutscht sie,
wenn man loslässt. Auf einer Schräge mit weniger als etwa 0.2 gleitet sie von selbst
hinunter und kommt nur mit Anlauf hinauf. Solange sie ohne Eingabe rutscht, ist ihr
Zustand `slip`.

Auch Kisten rutschen, wo es weniger als 0.5 hält: Nach einem Schubs gleiten sie weiter
und einen glatten Hang von selbst hinunter. Bei 0 hält sie erst auf, was im Weg steht
oder wo das Eis endet. Unterwegs treffen sie Gegner wie geworfen.

Gegner rutschen genauso. Wer das nicht soll, bekommt `grip 1`, und als Gegenstand werden
daraus Steigeisen:

```text
item steigeisen
  boost grip 1 10000
```

### Schwung und Rollen

```text
hero
  momentum 330
  roll 12
  spin 340

mark windhose
  launch 330
mark zweig
  launch 150 -330
```

Mit `momentum` wird die Figur bergab schneller als sonst und bergauf langsamer. Was sie
zu schnell ist, behält sie eine Weile, solange man in die Richtung hält. Endet eine
Schräge, fliegt sie mit genug Tempo darüber hinaus: Das ist eine Schanze.

Mit `roll` rollt sie sich ein, sobald man im Lauf Runter drückt. Rollend wird sie auf
jeder Schräge schneller, trifft Gegner, die sich treten lassen, und bricht Blöcke mit
`hit`. Ein Sprung rollt sie wieder aus, sonst rollt sie, bis sie fast steht.

Mit `spin` lädt sie sich im Stehen auf: Runter halten, Springen tippen, bis zu dreimal,
und loslassen. Ihr Zustand ist solange `spin`, danach `roll`.

Eine Marke mit `launch` stößt die Figur beim Betreten an, mit einer zweiten Zahl auch
nach oben oder unten. Wer schon schneller ist, bleibt es.

Am besten steckt das alles in einem Gegenstand (`boost momentum 330`, `boost roll 12`):
Ohne `momentum` und `roll` spielt sich ein Level wie immer.

### Loopings

```text
level rollberg
  loop 91 25 6 280
```

`loop spalte zeile größe [tempo]` stellt einen Looping auf: ein Kreis, so breit und hoch
wie `größe` Kacheln, mit der linken oberen Ecke in dieser Kachel. Er steht auf dem Boden
darunter, und in seinem Quadrat ist die Karte leer. Fährt die Figur unten durch seine Mitte,
kommt das Ereignis `loop`, und sie fährt an der Innenseite hinauf.

Im Looping zählt nur der Schwung, lenken kann sie nicht; springen geht, von der Bahn weg zur
Mitte hin. Ist sie unten mindestens so schnell wie `tempo` (300 Pixel je Sekunde), kommt sie
einmal herum und läuft dahinter weiter. Etwas langsamer fällt sie oben herunter, noch
langsamer rollt sie zurück, und wer nicht halb so schnell ist, läuft unten einfach durch.
Steht im Kreis eine feste Kachel, fällt sie dort heraus.

Der Looping ist keine Kachel. `HOP_LOOPS`, `HOP_LOOP_X`, `HOP_LOOP_Y` und
`HOP_LOOP_RADIUS` sagen, wo man ihn zeichnet, und `HOP_ANGLE`, wie weit die Figur darin
gekippt ist. Die Zeichenhilfe zeichnet den Ring (Farbe `loop`) und kippt die Figur um ihre
Füße.

### Riesenräder

```text
platform gondel
  size 24 6
level a
  wheel 12 6 64 8000 4 gondel
```

`wheel spalte zeile halbmesser ms anzahl plattform` hängt so viele Gondeln an einen Kreis
um die Mitte dieser Kachel, gleichmäßig verteilt. In `ms` Millisekunden drehen sie sich
einmal herum, im Uhrzeigersinn; eine negative Zeit dreht andersherum. Die Gondeln bleiben
waagerecht (die Mitte ihrer Oberkante liegt auf dem Kreis) und nehmen mit, wer darauf
steht, wie jede fahrende Plattform. Wo sie stehen, folgt allein aus der Zeit.

`HOP_THING_GET(h, i, "hub_x")` und `"hub_y"` nennen die Nabe einer Gondel. Die
Zeichenhilfe zeichnet die Speichen (Farbe `loop`).

### Wippen

```text
platform wippe
  size 64 6
  tilt 20 500
```

Mit `tilt` ist eine Plattform eine Wippe: Sie dreht sich um ihre Mitte und kippt zur
Seite, auf der mehr Last steht (Figuren, Gegner, Kisten; je weiter außen, desto mehr),
bis `grad` Grad (1 bis 45, Vorgabe 20) in `ms` Millisekunden (Vorgabe 500). Ohne Last
oder mit Last genau in der Mitte wird sie wieder gerade. Wer darauf steht, geht mit
hinauf und hinunter; schräg geht man darauf wie auf einer Schräge aus Kacheln. Stößt
ein Ende an eine Kachel, kippt sie nicht weiter. Eine Wippe fährt nicht (`move`).

`HOP_THING_GET(h, i, "angle")` sagt, wie weit sie gekippt ist (Grad, positiv = rechts
tiefer). Die Zeichenhilfe zeichnet sie schräg, auch ein Bild.

## Aus Tiled oder aus einem Feld

`HOP_LEVEL_LOAD` liest eine Karte aus Tiled (JSON, Kacheln als CSV). Die
Kachelart steht im Tileset in der Eigenschaft `kind` (`slope_up`, `ice`), wie gut
sie hält, als Zahl in `grip`.
Kennt ein Tileset nur `solid`, wie es `tile_collide` liest, geht das auch;
ohne beides ist jede Kachel fest. Eigenschaften der Karte sind eigene Werte des Levels
(`weather`). Objekte werden zu Dingen: ihr Typ ist der
Name aus der `.hop`-Datei, der Typ `start` ist der Start der Figur, ein
Rechteck vom Typ `room` ein Raum der Kamera, vom Typ `secret` ein geheimer Raum, vom Typ
`loop` ein Looping (das Tempo in der Eigenschaft `speed`).

`HOP_LEVEL_NEW` nimmt Zeichenreihen, zum Beispiel aus `mapgen` oder `wfc`:

```basic
HOP_LEVEL_NEW(h, ["..........", ".@..o...>.", "##########"], "waldrand")
```

## Schritte und Ereignisse

`HOP_STEP` rechnet innen immer mit 1/120 Sekunde. Ein Sprung ist darum bei
30 wie bei 144 Bildern gleich hoch, und dieselben Eingaben ergeben überall
dasselbe Spiel. `HOP_SET_INPUT` nimmt, was **gehalten** wird; das Drücken
erkennt das Modul selbst.

Was geschah, holt `HOP_NEXT$` ab, eines nach dem anderen, bis `""` kommt:

| Ereignis | Wann |
|---|---|
| `jump`, `land`, `dash`, `grab`, `splash` | gesprungen, gelandet, Sprint, an einer Kante oder einem Seil, ins Wasser |
| `hook` | der Enterhaken hat gegriffen |
| `mount`, `dismount` | auf ein Reittier gestiegen, von ihm herunter (`HOP_EVENT_THING` nennt es) |
| `item` | etwas eingesammelt (`gives` hat schon gezählt) |
| `roll`, `charge` | losgerollt, sich ein Stück aufgeladen |
| `loop` | in einen Looping gefahren |
| `pound`, `warp` | beim Stampfen aufgekommen, durch ein Tor gegangen |
| `pipe`, `fire` | in eine Röhre gestiegen, aus einer Kanone geschossen |
| `enter`, `checkpoint` | eine Marke betreten; beim ersten Mal auch gespeichert |
| `secret` | einen geheimen Raum gefunden |
| `spring`, `switch`, `door`, `locked` | Feder oder `launch`, Schalter, eine Tür ging auf oder zu, der Schlüssel fehlt |
| `stomp`, `kick`, `hit`, `kill` | auf einen Gegner gesprungen, seinen Panzer weggetreten, ihn getroffen, er ist besiegt |
| `phase`, `call` | ein Gegner kommt in die nächste Phase, er ruft einen anderen |
| `break`, `burst` | ein Block brach oder eine Kiste wurde zerdrückt, ein Schuss schlug ein |
| `shoot` | die Figur schoss |
| `hurt`, `crush`, `drown`, `dead` | getroffen, von einer Plattform oder Kiste zerquetscht, die Luft ist aus, tot |
| `scatter` | der Treffer kostete statt Leben, was `scatter` nennt |
| `fade` | ein `boost` auf Zeit oder bis zum Treffer ist vorbei |
| `goal` | am Ziel |

Das Ding dazu nennt `HOP_EVENT_THING`, den Ort `HOP_EVENT_X` und
`HOP_EVENT_Y`. Was daraus wird, entscheidet das Programm:

```basic
IF e = "item" THEN
    IF HOP_THING_KIND$(h, HOP_EVENT_THING(h)) = "feder" THEN HOP_SET(h, "air_jumps", 1)
END IF
```

Bei `stomp` sagt `HOP_EVENT_VALUE`, der wievielte Tritt in Folge es war: Springt die
Figur von einem Gegner auf den nächsten, ohne dazwischen den Boden zu berühren, zählt es
1, 2, 3 …, und erst das Landen fängt wieder bei 1 an. Was eine Kette wert ist, bleibt
dem Programm:

```basic
IF e = "stomp" THEN punkte = punkte + 100 * HOP_EVENT_VALUE(h)
```

### Schießen und schlagen

`shoot` unter `hero` sagt, womit die Figur schießt. Der Schuss braucht `friendly`: So
trifft er Gegner statt der Figur. Mit einem Zähler dahinter kostet jeder Schuss einen
davon, und ein Gegenstand füllt ihn auf:

```text
hero
  shoot funke 250 glut
shot funke
  friendly
item glut
  gives glut 10
```

```basic
IF KEY_DOWN(KEY_X) THEN HOP_SHOOT(h)
IF KEY_HIT(KEY_C) THEN HOP_ATTACK(h, 20)
```

`HOP_SHOOT` darf man jedes Bild rufen, die Pause hält es selbst ein. Wie viele Schüsse
noch da sind, sagt `HOP_GET(h, "shots")`. Schüsse in andere Richtungen setzt
`HOP_THING_ADD` ins Level, und `HOP_THING_PUSH` lenkt sie.

## Spielstand

`HOP_SAVE$` liefert einen Text: das Level, den letzten Speicherpunkt, Zähler,
Werte der Figur, was im Level geschafft ist und welche Level geschafft sind. `HOP_RESTORE` fängt dort
wieder an, mit vollem Leben. Ein Stand überlebt, dass sich die Karte ändert.

```basic
IF e = "checkpoint" THEN FILE_WRITE("wald.stand", HOP_SAVE$(h))
' und beim Start
IF FILE_EXISTS("wald.stand") THEN HOP_RESTORE(h, FILE_READ$("wald.stand"))
```

`HOP_STATE$` sagt, was die Figur gerade tut. Die Wörter passen als Namen für
`SPRITE_PLAY`.

## Weltkarte

```text
world insel "Die Insel"
  1 = waldrand
  2 = hoehle
  3 = gipfel
  map
    @-1-2
    ..|..
    ..+-3
```

Ein Block `world` ist eine Karte über den Leveln: `@` ist der Anfang, jedes
andere Zeichen ein Level (`zeichen = level`), `-`, `|` und `+` sind Wege, `.`
ist leer. Ein Weg führt von Knoten zu Knoten und darf um Ecken gehen, sich aber
nicht verzweigen; eine Kreuzung ist ein Knoten. Ein Feld der Weltkarte ist so
groß wie eine Kachel.

Einen Weg geht die Figur, wenn eines seiner Enden geschafft ist: Ein Level ist
geschafft, sobald eine Figur sein Ziel erreicht hat (`HOP_LEVEL_DONE`), der
Anfang ist es immer. So öffnet jedes geschaffte Level die Wege, die von ihm
fortführen.

```basic
IMPORT "hop"
IMPORT "hop/view.dh"
DIM h AS HOP = HOP_LOAD("insel.hop")
SCREEN(480, 270, "Insel", 2)
DIM v AS HopView = NEW HopView(h, 480, 270)
DIM wahl AS STRING
HOP_WORLD_START(h, "insel")
WHILE NOT QUITREQUESTED()
    wahl = v.ControlWorld()
    IF wahl <> "" THEN
        HOP_LEVEL_START(h, wahl)
        ' ... das Level spielen, bis "goal" oder aufgegeben ...
        HOP_WORLD_START(h, "insel")
    END IF
    v.DrawWorld()
    FLIP()
WEND
```

`HOP_WORLD_START` stellt die Figur an den Knoten des zuletzt angefangenen Levels,
sonst an den Anfang. `HOP_WORLD_GO(h, dx, dy)` geht los, `HOP_WORLD_STEP(h, dt)`
weiter, `HOP_WORLD_LEVEL$` sagt, an welchem Level sie steht. Wer selbst zeichnet,
fragt `HOP_WORLD_ROWS` und je Feld `HOP_WORLD_STATE$` (`path`, `start`, `done`,
`open`, `locked`). `HopView.DrawWorld` zeichnet Wege und Knoten in den Farben
dieser Namen (`SetColor("done", ...)`) und die Figur; `ControlWorld` geht mit
Pfeilen, WASD oder Stick und liefert das Level, wenn dort Leertaste oder Enter
gedrückt wird.

Was geschafft ist, steht im Spielstand (`HOP_SAVE$`); wer einen eigenen führt,
setzt es mit `HOP_LEVEL_SET_DONE`.

## Kamera

`HOP_CAMERA_SET` sagt, wie viele Pixel der Welt ins Bild passen. Danach nennen
`HOP_CAMERA_X` und `HOP_CAMERA_Y` die linke obere Ecke:

```basic
HOP_CAMERA_SET(h, 480, 270)
' in jedem Bild, nach HOP_STEP
CAMERA_SET(INT(HOP_CAMERA_X(h)), INT(HOP_CAMERA_Y(h)))
```

Die Kamera geht erst mit, wenn die Figur eine Ruhezone verlässt (`zone`, 16
Pixel), schaut dann in Laufrichtung voraus (`ahead`, 40 Pixel) und hüpft nicht
bei jedem Sprung mit. Sie bleibt im Level. Soll sie in einem Teil davon
bleiben, solange die Figur dort ist, bekommt das Level Räume. Die vier Zahlen
sind Spalte, Reihe, Breite und Höhe in Kacheln:

```text
level muehle
  room 0 0 57 20
  room 57 0 61 20
```

Mit `scroll` fährt die Kamera von selbst weiter, so viele Pixel je Sekunde nach rechts und
unten (negativ: nach links und oben). Ihr Rand nimmt die Figur mit. Drückt eine Wand
sie dabei aus dem Bild, ist sie platt, und wer hinter einer steigenden Kamera
zurückbleibt, fällt heraus. Am Ende des Levels und am Ziel bleibt sie stehen.

```text
level flucht
  scroll 48
```

Beim Wechsel des Raums schwenkt die Kamera hinüber. Der Hintergrund läuft langsamer mit,
wenn man sie malnimmt:

```basic
DRAW_IMAGE(berge, -INT(HOP_CAMERA_X(h) * 0.3), 0)
```

## Zeit und Geist

`HOP_TIME` zählt die Sekunden seit dem Anfang des Levels und bleibt am Ziel
stehen. `HOP_REPLAY$` liefert den Lauf als Text (rund sechs Kilobyte je
Minute), und `HOP_GHOST_ADD` lässt ihn beim nächsten Mal als Geist mitlaufen:

```basic
HOP_LEVEL_START(h, "waldrand")
DIM geist AS INTEGER = -1
IF FILE_EXISTS("waldrand.lauf") THEN geist = HOP_GHOST_ADD(h, FILE_READ$("waldrand.lauf"))
' in jedem Bild
IF geist >= 0 THEN BOX(HOP_GHOST_X(h, geist) - 6, HOP_GHOST_Y(h, geist) - 22, HOP_GHOST_X(h, geist) + 5, HOP_GHOST_Y(h, geist) - 1, RGBA(200, 220, 255, 90))
' am Ziel
IF e = "goal" THEN FILE_WRITE("waldrand.lauf", HOP_REPLAY$(h))
```

Aufgezeichnet wird die Spur der Figur und nicht ihre Tasten. Ein alter Lauf
bleibt darum gültig, auch wenn sich Gegner, Werte oder das Programm ändern. Ein
Geist berührt nichts. Er endet mit dem Level.

## Mehrere Spieler

`HOP_SET_PLAYERS` lässt bis zu vier Figuren zugleich spielen. Wer mitten im Level
dazukommt, steht neben den anderen. Die Befehle der Figur nehmen am Ende `player`,
ab 0 gezählt; ohne Angabe ist der erste Spieler gemeint.

```basic
IMPORT "hop"
DIM h AS HOP = HOP_LOAD("wald.hop")
DIM p AS INTEGER
SCREEN(480, 270, "hop", 2)
HOP_SET_PLAYERS(h, 2)
HOP_LEVEL_START(h, "waldrand")
WHILE NOT QUITREQUESTED()
    HOP_SET_INPUT(h, AXISX(), 0, KEYDOWN(KEY_SPACE))
    HOP_SET_INPUT(h, KEYDOWN(KEY_L) - KEYDOWN(KEY_J), 0, KEYDOWN(KEY_I), player: 1)
    HOP_STEP(h, DELTA())
    CLS()
    FOR p = 0 TO HOP_PLAYERS(h) - 1
        IF HOP_HEALTH(h, p) = 0 THEN HOP_RESPAWN(h, p)
        BOX(HOP_X(h, p) - 5, HOP_Y(h, p) - 20, HOP_X(h, p) + 5, HOP_Y(h, p), WHITE)
    NEXT
    FLIP()
WEND
```

* **Gemeinsam** sind Zähler, Speicherpunkte, Schalter und Türen. Leben und Werte
  hat jeder für sich; wer dazukommt, kann, was der erste kann.
* **Wiederkommen:** `HOP_RESPAWN(h, p)` holt einen Spieler neben einen, der noch
  lebt. Lebt keiner mehr, fangen alle am Speicherpunkt an.
* **Wem es geschah,** sagt `HOP_EVENT_PLAYER`. Das Ziel meldet jeder einmal, die Uhr
  bleibt beim ersten stehen.
* **Figuren laufen durcheinander hindurch.** Eine Kiste schieben sie zusammen; wer
  auf der anderen Seite steht, hält sie auf.
* **Die Kamera** folgt dem ersten, der lebt, und rückt auf die anderen zu. Wer sehr
  weit zurückbleibt, gerät aus dem Bild. Dann holt ihn `HOP_RESPAWN(h, 1)` nach, oder das
  Bild teilt sich (siehe unten).
* **Der Geist** aus `HOP_REPLAY$` läuft den Weg des ersten Spielers. Wie viele
  mitspielen, steht nicht im Spielstand, das bestimmt das Programm.

`HopView` teilt das Bild von selbst, wenn nicht mehr alle hineinpassen, und fügt es wieder
zusammen, sobald sie nah genug beieinander sind (`Split(FALSE)` schaltet das ab). Wer selbst
zeichnet, gibt jedem Spieler mit `player` eine eigene Kamera und fragt `HOP_APART`:

```basic
FOR p = 0 TO 1
    HOP_CAMERA_SET(h, 240, 270, player: p)
NEXT
IF HOP_APART(h) THEN
    FOR p = 0 TO 1
        SCISSOR(p * 240, 0, 240, 270)
        CAMERA_SET(INT(HOP_CAMERA_X(h, p)) - p * 240, INT(HOP_CAMERA_Y(h, p)))
        ' ... die Welt zeichnen
        CAMERA_RESET()
        SCISSOR_END()
    NEXT
END IF
```

`HOP_APART` richtet sich nach der gemeinsamen Kamera, sie muss also auch eingestellt sein. In
einem Level mit `scroll` bleibt es ein Bild.

## Befehle

| Befehl | Was es tut |
|---|---|
| `HOP_LOAD(path)` | liest eine Datei (UTF-8) |
| `HOP_NEW(source, name = "hop")` | liest einen Text; `name` steht in Fehlern statt der Datei |
| `HOP_FREE(hop)` | gibt alles frei |
| `HOP_LEVELS(hop)` | die Namen der Level in der Datei |
| `HOP_LEVEL$(hop)` | das laufende Level, `""` ohne |
| `HOP_LEVEL_TITLE$(hop, level = "")` | der Titel eines Levels, ohne Namen der des laufenden |
| `HOP_LEVEL_GET(hop, name [, fallback])` | ein eigener Wert des laufenden Levels; `fallback`, wenn es ihn nicht gibt |
| `HOP_LEVEL_START(hop, level)` | fängt ein Level an; Werte und Zähler der Figur bleiben |
| `HOP_LEVEL_DONE(hop, level)` | ob das Level geschafft ist: eine Figur war am Ziel; bleibt über `HOP_LEVEL_START` und steht im Spielstand |
| `HOP_LEVEL_SET_DONE(hop, level, done = TRUE)` | setzt ein Level als geschafft oder nicht, etwa aus einem eigenen Spielstand |
| `HOP_WORLDS(hop)` | die Namen der Weltkarten (`world`) in der Datei |
| `HOP_WORLD_START(hop, world)` | betritt eine Weltkarte: am Knoten des zuletzt angefangenen Levels, sonst am Anfang `@` |
| `HOP_WORLD$(hop)` | der Name der laufenden Weltkarte |
| `HOP_WORLD_TITLE$(hop, world = "")` | der Titel einer Weltkarte, ohne Namen der laufenden |
| `HOP_WORLD_GO(hop, dx, dy)` | geht los in die Richtung (die größere von `dx`, `dy` zählt), wenn dort ein Weg ist und ein Ende davon geschafft. FALSE = kein Weg, gesperrt oder schon unterwegs |
| `HOP_WORLD_STEP(hop, dt, speed = 4)` | geht `dt` Sekunden weiter, `speed` Felder je Sekunde; TRUE, wenn sie dabei an einem Knoten ankam |
| `HOP_WORLD_X(hop)`, `HOP_WORLD_Y(hop)` | wo die Figur auf der Weltkarte steht, Mitte in Pixeln (ein Feld = eine Kachel) |
| `HOP_WORLD_LEVEL$(hop)` | das Level des Knotens, an dem sie steht; leer am Anfang und unterwegs |
| `HOP_WORLD_ROWS(hop)` | die Reihen der Karte, wie sie in der Datei stehen |
| `HOP_WORLD_STATE$(hop, col, row)` | ein Feld der Karte: leer, `path`, `start`, `done` (geschafft), `open` (erreichbar) oder `locked` |
| `HOP_LEVEL_LOAD(hop, path, layer = "")` | fängt eine Karte aus Tiled an; `layer` wählt die Kachelebene |
| `HOP_LEVEL_NEW(hop, rows, like = "")` | fängt ein Level aus Zeichenreihen an, mit den Zeichen des Levels `like` |
| `HOP_LEVEL_WIDTH(hop)` | Breite des Levels in Pixeln |
| `HOP_LEVEL_HEIGHT(hop)` | Höhe des Levels in Pixeln |
| `HOP_WATER_Y(hop)` | wo der Wasserspiegel steht (`flood`), in Pixeln; ohne Wasser die Unterkante des Levels |
| `HOP_WATER_SET(hop, y, ms = 0)` | lässt den Wasserspiegel in `ms` Millisekunden nach `y` gehen, 0 = sofort; die Unterkante des Levels = kein Wasser |
| `HOP_TILE_SIZE(hop)` | Seite einer Kachel |
| `HOP_TILE$(hop, column, row)` | Art einer Kachel (`solid`, `slope_up` …), `""` außerhalb |
| `HOP_TILE_GRIP(hop, column, row)` | wie gut es auf einer Kachel hält: 1 = fest, 0 = spiegelglatt |
| `HOP_SET_TILE(hop, column, row, kind, image = -1, grip = -1)` | setzt eine Kachel; `FALSE`, wenn dort jemand im Weg ist |
| `HOP_TILES(hop, column, row, columns, rows)` | die Bildnummern eines Ausschnitts, Reihe um Reihe: Zeichen der Karte oder GID aus Tiled, 0 = leer |
| `HOP_SECRETS(hop, found = FALSE)` | wie viele geheime Räume das Level hat, mit `found` wie viele davon gefunden sind |
| `HOP_COVER(hop, column, row)` | wie dicht eine Kachel verdeckt ist: 1 = ganz (geheimer Raum), 0 = gar nicht |
| `HOP_LOOPS(hop)` | wie viele Loopings das Level hat |
| `HOP_LOOP_X(hop, loop)` | Mitte eines Loopings, waagerecht |
| `HOP_LOOP_Y(hop, loop)` | Mitte eines Loopings, senkrecht |
| `HOP_LOOP_RADIUS(hop, loop)` | Halbmesser eines Loopings bis zu den Füßen |
| `HOP_SET_INPUT(hop, x, y, jump, run = FALSE, dash = FALSE, player = 0)` | was der Spieler hält: Richtung -1 bis 1, Springen, Rennen, Sprint |
| `HOP_STEP(hop, dt)` | rechnet die vergangenen Sekunden weiter |
| `HOP_X(hop, player = 0)` | Mitte der Füße zum Zeichnen |
| `HOP_Y(hop, player = 0)` | Höhe der Füße zum Zeichnen |
| `HOP_VX(hop, player = 0)` | Geschwindigkeit nach rechts |
| `HOP_VY(hop, player = 0)` | Geschwindigkeit nach unten |
| `HOP_STATE$(hop, player = 0)` | `idle`, `run`, `brake`, `slip`, `jump`, `fall`, `glide`, `pound`, `duck`, `roll`, `spin`, `slide`, `hang`, `push`, `swing`, `climb`, `swim`, `dash`, `hurt`, `cannon`, `pipe` oder `dead` |
| `HOP_ANGLE(hop, player = 0)` | wie weit die Figur im Looping gekippt ist, in Grad im Uhrzeigersinn um die Füße; sonst 0 |
| `HOP_FACING(hop, player = 0)` | 1 = schaut nach rechts, -1 = nach links |
| `HOP_ON_GROUND(hop, player = 0)` | steht sie? |
| `HOP_PUSH(hop, vx, vy, player = 0)` | stößt sie; die Steuerung setzt kurz aus |
| `HOP_SET_POS(hop, x, y, player = 0)` | versetzt sie (Mitte der Füße); ein Fehler, wenn dort kein Platz ist |
| `HOP_SET(hop, name, value, player = 0)` | ändert einen Wert der Figur |
| `HOP_GET(hop, name, player = 0)` | ein Wert der Figur, dazu `width` und `height`, wie groß sie gerade ist (ohne Reittier), `mount`, das Reittier (-1 = keins), `breath_left`, wie viele ms die Luft noch reicht, und `shots`, wie oft sie noch schießen kann (-1 = beliebig oft) |
| `HOP_BOOST_LEFT(hop, name)` | wie viele ms ein `boost` auf diesen Wert noch wirkt, 0 = keiner, -1 = bis zum nächsten Treffer |
| `HOP_HURT(hop, amount = 1, player = 0)` | verletzt sie; `FALSE`, solange sie nach einem Treffer sicher ist |
| `HOP_HEALTH(hop, player = 0)` | ihr Leben, 0 = tot |
| `HOP_RESPAWN(hop, player = -1)` | stellt alle mit vollem Leben an den Start oder den letzten Speicherpunkt, lebende Gegner, alle Kisten und Seile auf ihren Platz; mit `player` kommt nur dieser wieder, neben einem, der noch lebt |
| `HOP_SET_PLAYERS(hop, count)` | so viele spielen mit, 1 bis 4 |
| `HOP_PLAYERS(hop)` | wie viele mitspielen |
| `HOP_COUNT(hop, name)` | wie viel gesammelt ist |
| `HOP_SET_COUNT(hop, name, value)` | setzt einen Zähler |
| `HOP_NEXT$(hop)` | das nächste Ereignis, `""` = keins mehr |
| `HOP_EVENT_THING(hop)` | das Ding dazu, -1 ohne |
| `HOP_EVENT_PLAYER(hop)` | der Spieler, dem es geschah, ab 0; -1 = keinem |
| `HOP_EVENT_X(hop)` | wo es geschah |
| `HOP_EVENT_Y(hop)` | wo es geschah |
| `HOP_EVENT_VALUE(hop)` | eine Zahl zum Ereignis: bei `stomp` der wievielte Tritt in Folge, ohne dazwischen den Boden zu berühren; sonst 0 |
| `HOP_THINGS(hop, name = "")` | die Nummern der Dinge, die da sind, mit `name` nur diese, in jeder Phase |
| `HOP_THING_KIND$(hop, thing)` | der Name in der Datei, bei einem Gegner mit `phase` der seiner Phase |
| `HOP_THING_TYPE$(hop, thing)` | was für ein Ding es ist: `item`, `mark`, `platform`, `enemy`, `shot`, `door`, `block`, `crate` oder `rope` |
| `HOP_THING_X(hop, thing)` | Mitte des Dings |
| `HOP_THING_Y(hop, thing)` | seine Unterkante |
| `HOP_THING_STATE$(hop, thing)` | `idle`, `on` (betreten, gedrückt, bröckelt), `open` oder `closed` (Tür), `open` (eine Plattform, solange man hindurchkommt), `carried` (eine Kiste, die jemand trägt), `gone` (weg); ein Gegner wie `HOP_STATE$`, dazu `fly`, `shell` (liegt im Panzer) und `roll` (rutscht darin) |
| `HOP_THING_GET(hop, thing, name [, fallback])` | ein eigener Wert, dazu `width`, `height`, `open` einer Tür, `top_x` und `top_y` eines Seils, `hub_x` und `hub_y` einer Gondel, `left` einer Plattform mit `blink`, eines Gegners im Panzer, eines Schalters auf Zeit und eines verlorenen Gegenstands (ms), `health`, `max_health`, `speed` … und `angle` eines Gegners (wie weit ihn `crawl` gerade dreht, 0 = am Boden) und einer Wippe (Grad, positiv = rechts tiefer) |
| `HOP_THING_SET(hop, thing, name, value)` | ändert einen eigenen Wert, `open` einer Tür oder `health`, `speed` … eines Gegners |
| `HOP_THING_FACING(hop, thing)` | Blickrichtung eines Gegners oder Schusses, 1 = rechts, -1 = links (mit `crawl`: bevor man ihn um `angle` dreht) |
| `HOP_THING_ADD(hop, name, x, y, player = 0)` | stellt ein Ding ins Level (Mitte der Unterkante) und liefert seine Nummer, -1 = kein Platz |
| `HOP_THING_REMOVE(hop, thing)` | nimmt ein Ding weg, ohne Ereignis |
| `HOP_THING_AT(hop, x, y, name = "")` | das Ding an dieser Stelle, -1 = keins |
| `HOP_THING_PUSH(hop, thing, vx, vy)` | stößt einen Gegner oder lenkt einen Schuss um |
| `HOP_THING_HURT(hop, thing, amount = 1)` | trifft einen Gegner; `FALSE`, solange er nach einem Treffer sicher ist |
| `HOP_THING_SET_INPUT(hop, thing, x, y, jump = FALSE, run = FALSE, dash = FALSE)` | lenkt einen Gegner mit `free` |
| `HOP_ATTACK(hop, reach, height = 0, amount = 1, player = 0)` | ein Hieb nach vorn, so viele Pixel weit; liefert, wie viele Gegner und Blöcke er traf |
| `HOP_DISMOUNT(hop, player = 0)` | steigt vom Reittier (`ride` unter `item`) ab; es bleibt stehen, wo es war. FALSE = sie reitet nicht |
| `HOP_HOOK(hop, dx, dy, player = 0)` | wirft den Enterhaken (`hook` unter `hero`) in diese Richtung; liefert, ob er griff. Er greift nur in der Luft, in die erste feste Kachel über ihr in Reichweite |
| `HOP_SHOOT(hop, player = 0)` | schießt nach vorn, wie bei `shoot` steht; liefert den Schuss, -1 = gerade nicht |
| `HOP_LIFT(hop, player = 0)` | hebt die Kiste vor der Figur über den Kopf, sonst die unter ihr, und liefert ihre Nummer, -1 = keine da oder kein Platz |
| `HOP_THROW(hop, vx = 200, vy = -140, player = 0)` | wirft die getragene Kiste nach vorn (Pixel je Sekunde), mit `vx` 0 stellt sie sie ab; `FALSE` = kein Platz |
| `HOP_CARRIED(hop, player = 0)` | die Nummer der Kiste, die die Figur trägt, -1 = keine |
| `HOP_SAVE$(hop)` | was geschafft ist, als Text |
| `HOP_RESTORE(hop, state)` | liest einen Stand von `HOP_SAVE$` |
| `HOP_CAMERA_SET(hop, width, height, ahead = 40, zone = 16, player = -1)` | stellt die Kamera ein: sichtbarer Ausschnitt, Vorausschau, Ruhezone; mit `player` die eigene eines Spielers |
| `HOP_CAMERA_X(hop, player = -1)` | linker Rand des Bilds in der Welt |
| `HOP_CAMERA_Y(hop, player = -1)` | oberer Rand des Bilds in der Welt |
| `HOP_APART(hop)` | TRUE, solange nicht alle Spieler in ein Bild passen |
| `HOP_TIME(hop)` | Sekunden seit dem Anfang des Levels; am Ziel bleibt die Uhr stehen |
| `HOP_REPLAY$(hop)` | der Lauf als Text; leer nach `HOP_RESTORE` mitten im Level |
| `HOP_GHOST_ADD(hop, replay)` | lässt einen Lauf als Geist mitlaufen und liefert seine Nummer |
| `HOP_GHOST_X(hop, ghost)` | Mitte seiner Füße |
| `HOP_GHOST_Y(hop, ghost)` | Höhe seiner Füße |
| `HOP_GHOST_STATE$(hop, ghost)` | was er tut, wie `HOP_STATE$`; `gone`, wenn sein Lauf vorbei ist |
| `HOP_GHOST_FACING(hop, ghost)` | 1 = schaut nach rechts, -1 = nach links |
| `HOP_GHOST_TIME(hop, ghost)` | wie viele Sekunden sein Lauf dauerte |

Ein Ding behält seine Nummer. Nur was im Spiel dazukam (ein Schuss etwa), gibt
sie zehn Sekunden nach seinem Ende frei.

## Grenzen

Schrägen gibt es in vier Steigungen (ein Viertel, die Hälfte, 45 Grad und steil, doppelt so steil); rund geht es nur im Looping (`loop`), der als Kreis
über dem Boden steht. Plattformen drehen sich nur als Wippe (`tilt`) und kippen dabei nie über 45 Grad; frei drehende Körper gibt es in `physics2d`.
Ein Level hat höchstens 4 Millionen Kacheln und 100 000 Dinge. Gegner stehen
einander nur mit `bump` im Weg, und auch dann nur, wer selbst geht: Niemand schiebt
einen anderen, und wer fliegt, zählt nicht.

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch, mit Datei und
Zeile:
`HOP_LOAD: wald.hop:12: das Zeichen 'x' kennt das Level nicht`,
`HOP_SET_POS: bei 8, 40 ist kein Platz fuer die Figur`. Nach `HOP_FREE`
meldet sich das Handle wie jedes andere.

Der Entwurf mit den Entscheidungen steht in
[intern/entwurf-modul-hop.md](intern/entwurf-modul-hop.md).
