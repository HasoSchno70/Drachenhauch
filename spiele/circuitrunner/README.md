# Circuit Runner

Ein kachelbasiertes Puzzle-Spiel im Geist von **Chip's Challenge** (Atari Lynx /
MS), geschrieben in Drachenhauch. Sammle alle Daten-Chips, dann öffnet der Sockel
den Weg zum Ausgang — weiche Wasser, Feuer und Robotern aus, nutze Schlüssel,
Stiefel und schiebbare Blöcke.

> **Eigenständig, aber kompatibel.** Eigener Name und eigene Neon-Circuit-Grafik
> (kein Original-Artwork nachgezeichnet), aber **kompatibel mit dem originalen
> Levelformat** — heruntergeladene Fansite-Levelsets (`.dat`/`.ccl`, wie sie
> *Tile World* / *CCEdit* nutzen) lassen sich konvertieren und spielen.

![Tileset](assets/_contact.png)

## Spielen

```
dhrt run spiele/circuitrunner/circuitrunner.dh  # oder F5 in der IDE
```

Läuft im **randlosen Vollbild**. Im Menü mit den Pfeiltasten ein **Level-Set**
wählen, mit LEER/ENTER starten.

| Taste | Wirkung |
|---|---|
| Pfeile / WASD | bewegen + schieben |
| LEER / ENTER | bestätigen / weiter |
| R | Level neu starten |
| N | Level überspringen (Entwicklung) |
| P | Passwort eingeben → Level anspringen (Menü/Intro) |
| C | beim höchsten erreichten Level weitermachen (Menü) |
| M | Musik an/aus |
| T | Feind-Tempo umschalten (Menü): *ruhig* oder *original* |
| F1 / F2 | Musik leiser / lauter |
| F3 / F4 | Effekte leiser / lauter |
| F5 | Lösung aufzeichnen (nochmal = beenden) |
| F6 | aufgezeichnete Lösung abspielen |
| ESC | zurück / Menü |

**Feind-Tempo.** Vorgabe ist *ruhig*: die Roboter ziehen halb so oft wie du
(Zahn und Blob noch einmal halb so oft). *original* lässt sie im Spielertempo
laufen wie im MS-Regelwerk -- manche Fansite-Level sind genau darauf getimt.
Die Wahl steht in der Sicherung.

Ein **Gamepad** ist gleichwertig belegt: Steuerkreuz bewegt, **A**/**Start**
bestätigt, **B** geht zurück, **Y** startet den Level neu. Beim Sterben und beim
Erreichen des Ausgangs rüttelt es kurz.

### Lösungen aufzeichnen (F5/F6)

Ein hartes Level einmal geschafft und beim nächsten Mal nicht mehr gewusst, wie?
**F5** startet den Level neu und schreibt ab da jede Eingabe mit; erreichst du
den Ausgang, landet die Runde als `loesung_<set>_<level>.txt` neben dem Spiel.
**F6** spielt sie wieder ab — die Figur läuft die Lösung von selbst. Jede echte
Taste bricht die Wiedergabe ab und du übernimmst.

Aufgezeichnet wird je Spielschritt ein Zeichen: die Richtung, die du wolltest
(`O`, `L`, `U`, `R`, `.` = keine). Den Rest rechnet das Spiel nach — F5 und F6
starten den Level neu, setzen den Zufall auf denselben Startwert
(Zufalls-Laufbänder und Blobs würfeln!) und zählen die Zeit in Spielschritten.
Eine Aufnahme gilt immer nur für **das Level und das Feind-Tempo, in dem sie
entstand**. Stirbst du, wird sie verworfen; eine frühere Lösung bleibt dann
stehen. **R** beginnt eine laufende Aufnahme von vorn.

**Fortschritt & Bestzeiten** werden in `circuitrunner.save` (neben dem Spiel)
gesichert: pro Level die schnellste Lösungszeit (im HUD, Intro und Sieg-Overlay
angezeigt, „NEUER REKORD!" bei Verbesserung), pro Set das höchste erreichte
Level, dazu Lautstärke, Musikschalter und Feind-Tempo. Mit **P** ein 4-Buchstaben-Passwort eines Levels eintippen, um direkt
dorthin zu springen (Fansite-Sets bringen Passwörter mit; Demo-Set nicht).

## Eigene & heruntergeladene Level

Das Spiel scannt beim Start **alle `*.json`-Sets** in `levels/` und
`levels/_downloaded/` und bietet sie im Menü zur Auswahl an.

### Fansite-Sets (.dat / .ccl) konvertieren

Lade ein Set von einer Fansite (z. B. die frei verteilbaren *Chip's Challenge
Level Packs* CCLP1–5 von [bitbusters.club](https://bitbusters.club/)) und wandle
es um:

```
dhrt run spiele/circuitrunner/convert_dat.dh -- pfad\zu\CCLP1.dat [ausgabe.json]
```

Das schreibt `levels/CCLP1.json` (bzw. nach `levels/_downloaded/`, wenn dort
abgelegt) — beim nächsten Start erscheint das Set im Menü.

> Heruntergeladene Sets bitte in `levels/_downloaded/` ablegen (ist
> gitignoriert, da urheberrechtlich geschützt — nur die Daten der jeweiligen
> Autoren, nicht in diesem Repo enthalten).

### Eigene Level bauen

`make_demo_levels.dh` erzeugt die mitgelieferten Demo-Level aus ASCII-Karten —
eine einfache Vorlage für eigene Sets. Jedes Level wird beim Bau **validiert**
(Flood-Fill: alle Chips/Schlüssel erreichbar, Ausgang nur über den Sockel) —
so können keine unlösbaren Level entstehen:

```
dhrt run spiele/circuitrunner/make_demo_levels.dh  # -> levels/circuit_runner.json
```

## Grafik (128×128, supersampled)

Alle Kacheln werden **programmatisch** erzeugt (`make_tiles.dh`) in ein
Master-Sheet `assets/tiles.png` (16×14 Zellen à 128 px; gedacht in
64er-Einheiten, gezeichnet auf 512 × 512 und in zwei Halbierungen verkleinert
— detailliert/farbig statt flach 8-bit), in dem die **Zellen-Position dem
Tile-Code entspricht**. Die Engine liest die Kachelgröße aus `tiles.json` und
zeichnet jede Kachel/Figur per `DRAWIMAGEPARTEX(sheet, code)`. Dazu schreibt
es `assets/tiles.json` (Code → Name, Kachelgröße) und `assets/_contact.png`
(Kontaktbogen zum Nachsehen).

```
dhrt run spiele/circuitrunner/make_tiles.dh
```

Bis 2026-09-14 war das `make_tiles.py` mit PIL. Die Drachenhauch-Fassung
zeichnet dieselbe Szene mit denselben Koordinaten und Farben, pixelgleich ist
das Bild aber nicht: je Kachel weicht die Deckung um höchstens 6 % ab, und der
weiche Schein um Schlüssel, Stiefel und Figuren ist etwas kräftiger (PIL
verwischte ihn gegen durchsichtiges Schwarz). Eine `tiles.dhsprite` entsteht
nicht mehr — das war das Format des Qt-Sprite-Editors. Die
HUD-Icons zeichnet die Engine direkt aus dem Sheet (`DRAWIMAGEPARTEX`), skaliert
in nativer Auflösung — keine separaten Icon-Dateien.

Gerendert wird zweischichtig: das Spielfeld kommt aus einem Render-Target in
voller Bildschirmgröße (92 % der Höhe, **stufenlos** — das Blatt hat
Mipmaps und wird weich gefiltert; bis 2026-11 wurde es nur ganzzahlig
vergrößert und blieb auf 1080p bei 576 Punkten). HUD/Menü-Text und Icons
kommen in **nativer Bildschirmauflösung** (TTF-Font `assets/font.ttf`,
Skalierung via `TEXTROT`).

Dazu, nur fürs Auge (die Spiellogik kennt es nicht): Figuren gleiten von
Zelle zu Zelle und werfen weiche Schatten, Chips, Schlüssel, Stiefel, Ausgang
und Feuer leuchten pulsierend, der Runner hat ein eigenes Licht, Aufsammeln,
Explosionen und Wasser sprühen Funken, beim Tod wackelt das Brett und färbt
sich kurz rot. Menü, Intro, Sieg und Tod sind Glas-Karten mit Neon-Rand, und
unten läuft eine Parade der Bewohner vorbei. Die Funken würfeln mit einem
eigenen Zufall — `RANDINT` bleibt der Spiellogik vorbehalten, damit
aufgezeichnete Lösungen (F5/F6) dieselbe Würfelfolge sehen.

## Levelformat (JSON-Set)

```jsonc
{ "name": "Circuit Runner", "ruleset": "ms|lynx",
  "levels": [ {
    "title": "...", "number": 1, "time": 0, "chips": 11,   // so viele verlangt der Sockel
    "hint": "...", "password": "ABCD",
    "width": 32, "height": 32,
    "upper": "<2048 Hex-Zeichen>",   // Ober-Layer: 1024 Tile-Codes
    "lower": "<2048 Hex-Zeichen>",   // Terrain unter Figuren/Blöcken
    "traps":   "bx,by,tx,ty;...",    // Knopf -> Falle
    "cloners": "bx,by,mx,my;...",    // Knopf -> Klon-Maschine
    "monsters":"x,y;..."             // Bewegungsreihenfolge
  } ] }
```

Die Tile-Codes (0x00–0x6F) sind identisch zum originalen Chip's-Challenge-
Objektsatz (siehe `assets/tiles.json` für die Namensliste).

## Mechanik

Voller Satz: Chips + Sockel + Ausgang · 4 Schlüssel & Türen (grün bleibt
erhalten) · Wasser (Flossen) · Feuer (Feuer-Stiefel) · Eis + Eis-Ecken
(Schlittschuhe) · Force-Böden + Zufalls-Force (Saug-Stiefel, Eingabe-Override) ·
schiebbare Blöcke (Block → Wasser = Dreck, → Bombe = Explosion) · Bomben · dünne
Wände & Eckwände · blaue Schein-/Echt-Blöcke · verdeckte Wände · Pass-once ·
Dieb · Teleporter · Toggle-Wände + grüner Knopf · Tanks + blauer Knopf · Cloner +
roter Knopf · Fallen.

**9 Monstertypen** mit eigener KI: Käfer (linke Wand), Paramecium (rechte Wand),
Gleiter, Feuerball, Ball (Bounce), Tank, Walker (Zufall bei Block), Blob
(Zufall), Teeth (Verfolger). Sie ziehen in der Bewegungsreihenfolge der
Levelliste; Teeth & Blob halb so schnell wie die übrigen.

Im Einzelnen gilt das **MS-Regelwerk**:

- Dünne Wände und Eisecken sperren nur ihre Kanten, nicht die ganze Kachel.
- Eine Falle hält Spieler, Block und Monster fest, bis jemand ihren braunen
  Knopf drückt oder auf ihm steht.
- Einen Knopf drückt, wer ihn betritt — Spieler, Block oder Monster. Stehen
  bleiben wirkt nicht noch einmal.
- Was auf einem Kloner steht, bleibt dort; der rote Knopf schickt eine Kopie
  los, auch von Blöcken.
- Monster gehen nicht auf Kies, Dreck, Türen, Chips, Stiefel, den Dieb und den
  Ausgang. Käfer und Walker meiden Feuer, der Feuerball übersteht es, der
  Gleiter überfliegt Wasser; die anderen gehen darin unter.
- Auf Eis prallt man an einer Wand ab und rutscht zurück.
- Ein Teleporter führt zum vorigen in Lesereihenfolge, von dem aus es
  weitergeht — auch für Blöcke und Monster.

**Animierte Kacheln** (HD-Tileset, 4 Frames je ~130 ms, Sheet-Zeilen 8–13):
Wasser-Wellen, Feuer-Flackern, scrollende Force-Rollbänder, pulsierender Ausgang,
Teleporter-Wirbel, Bomben-Funke, energetische Toggle-Wände, Sockel-Energiekern,
Cloner-Maschine, **flackernder Dieb sowie schimmernde Schlüssel und Stiefel**
(pulsierender Glow-Halo + Funkeln). Neue animierte Kachel: in `make_tiles.dh`
einen `frame`-Parameter ergänzen und in die `anim`-Liste aufnehmen (Frames ab
Zelle 160), dann `anim_base()` in der Engine erweitern.

## Dateien

| Datei | Zweck |
|---|---|
| `circuitrunner.dh` | die Spiel-Engine (Drachenhauch) |
| `make_tiles.dh` | Tileset-Generator → `assets/tiles.png`, `tiles.json`, `_contact.png` |
| `convert_dat.dh` | `.dat`/`.ccl` → JSON-Set (echte Fansite-Level) |
| `make_demo_levels.dh` | ASCII → `levels/circuit_runner.json` (5 Demos) |
| `download_sfx.dh`, `download_music.dh` | Soundeffekte und Musik neu laden |
| `levels/*.json` | Level-Sets (im Menü wählbar) |

Tests: `tests/pruef/werkzeuge/circuitrunner_regeln.dhtest` (die Regeln oben, je
Fall eine, und die Aufnahme) und
`tests/pruef/werkzeuge/werkzeug_circuitrunner.dhtest` -- die Engine selbst
(Monster-Reihenfolge/-Tempo, Bestzeiten, Passwort, Hinweissteine) und die
Werkzeuge (Konverter-Rundweg, Demo-Schema und -Datei, Downloads gegen einen
Gegenserver).

## Grenzen / Ideen

- Bestzeit: getimte Level werten die übrige Zeit (CC-Zeitbonus), ungetimte die kürzeste verbrauchte Zeit.
- Aufgezeichnete Lösungen (F5/F6) sind an Level **und** Levelset gebunden; ein geändertes Level macht die Aufnahme wertlos (sie läuft dann einfach ins Leere).
- Monster-Bewegungsreihenfolge innerhalb eines Ticks folgt der `monsters`-Liste; ungelistete Monster werden in Lese-Reihenfolge ergänzt (bei extrem timing-präzisen Puzzles möglich, dass Sonderfälle minimal abweichen).

## Sound & Musik

**Soundeffekte:** Kenney „Interface Sounds"
([kenney.nl](https://kenney.nl/assets/interface-sounds)), Lizenz **CC0 1.0**
(Public Domain, keine Attribution nötig) — als WAV in `assets/sfx/` eingecheckt.
Fehlt der Ordner, fallen die Effekte auf prozedurale Synth-Töne zurück.
Aktualisieren: `dhrt run spiele/circuitrunner/download_sfx.dh`.

**Hintergrundmusik:** nahtlos loopende CC0-Chiptunes von **Juhani Junkala**
([archive.org](https://archive.org/details/JuhaniJunkalafiveactionchiptunes),
CC0 1.0) als OGG in `assets/music/`: Titel-Loop in den Menüs, drei Level-Loops
die **pro Level rotieren** (`level1..3`, `cur_level MOD 3`) für Abwechslung, und
ein Ending-Track, wenn alle Level geschafft sind. Mit **M** an/aus. Fehlt der Ordner, läuft das Spiel still weiter.
Aktualisieren: `dhrt run spiele/circuitrunner/download_music.dh`.

**Lautstärke:** im HUD (rechtes Panel) gibt es während des Spiels zwei Slider
„Musik" und „Effekte" — getrennt regelbar über die Audio-Busse
(`AUDIO_BUS_VOLUME`), live ohne Neustart, per **Maus** oder Tastatur (**F1/F2**
Musik, **F3/F4** Effekte, je ±10 %). Mit **M** lässt sich die Musik ganz
stummschalten. Beides bleibt bis zum nächsten Start gespeichert.

## Lizenz / Hinweis

Grafik und Code sind eigenständig. „Chip's Challenge" ist eine eingetragene
Marke der jeweiligen Rechteinhaber; dieses Projekt ist ein unabhängiger Klon
und nicht damit verbunden. Heruntergeladene Levelsets gehören ihren Autoren.
Soundeffekte: Kenney (CC0), siehe `assets/sfx/CREDITS.txt`. Musik: Juhani
Junkala (CC0), siehe `assets/music/CREDITS.txt`.
