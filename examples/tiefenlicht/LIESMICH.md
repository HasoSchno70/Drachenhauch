# Tiefenlicht

Eine Demo in Drachenhauch von Hans Schnorrenberger: viereinhalb Minuten
Trance zum Träumen. Jeder Ton und jedes Bild wird gerechnet, es gibt keine
einzige Klang- oder Bilddatei. Die Reise geht vom Mondmeer hinab zu den
Quallen, durch einen Schwarm aus fünftausend Fischen zu einem singenden Wal,
mit ihm durch die Oberfläche in den Sternenhimmel und über eine leuchtende
Wiese bis ins Morgenlicht.

```
dhrt run main.dh                     # im Vollbild, von vorn
dhrt run main.dh -- --fenster        # im Fenster
dhrt run main.dh -- --ab 72          # ab Takt 72 (der Sprung aus dem Meer)
dhrt run main.dh -- --wav licht.wav  # nur die Musik als WAV schreiben
dhrt run main.dh -- --leicht         # feste Stufe 3, für schwächere Grafikkarten
dhrt run main.dh -- --stufe 0        # feste Güte 0 (voll) bis 4
dhrt run main.dh -- --stumm          # nur die Bilder, ohne die Musik zu rechnen
dhrt run main.dh -- --messen         # am Ende Bildrate und Spitze im Mischer
```

ESC beendet, F11 schaltet das Vollbild. Beim ersten Start entsteht die Musik;
auf einem Rechner mit acht oder mehr Kernen dauert das rund vier Sekunden.
Danach liegt sie im Temp-Ordner (`tiefenlicht-2.wav`, 49 MB), und es geht
sofort los. Wer an den Noten oder am Klang etwas ändert, zählt `MUSIK_STAND`
in `main.dh` weiter, sonst spielt die Demo die alte Fassung.

Zum Weitergeben als eigenständiges Programm (der Ordner `assets/shader` kommt
mit):

```
dhrt --export main.dh Tiefenlicht/Tiefenlicht.exe
```

## Die Musik

fis-Moll, 130 Schläge je Minute, 148 Takte. [Nachtflug](../nachtflug/LIESMICH.md)
spielt seine Klänge mit den Audio-Befehlen der Laufzeit; hier rechnet das
Programm jeden einzelnen Abtastwert selbst.

`klang.dh` ist das Studio:

* **Sägezahn-Schwärme** ohne Nebenfrequenzen (PolyBLEP), bis zu sieben Stimmen
  gegeneinander verstimmt und über das Panorama verteilt
* **Filter**, die mitten im Klang gleiten, Formanten für den Chor, Sättigung
* **Klavier und Glas** aus Teiltönen, die verschieden schnell verklingen
* **Echo** im Ping-Pong und ein **Hall** aus acht verkoppelten Verzögerungen,
  in den ruhigen Teilen 5,2 Sekunden lang
* die **Summe**: alles außer der Bassdrum weicht ihr aus (das Pumpen), der
  Bass bleibt unter 120 Hz in der Mitte, danach Kompressor und Limiter

`stueck.dh` ist das Stück: die Noten (`Partitur`) und die Instrumente
(`Spieler`). Je zwei Takte ein Akkord, das Thema geht über sechzehn Takte und
steigt mit jeder Viertaktgruppe. Am Schluss bleibt es stehen, und der Boden
darunter wechselt von fis-Moll nach A-Dur. Flächen, Arpeggio und Gegenstimme
weichen dem Thema aus: nirgends liegen zwei Töne einen Halbton nebeneinander.

| Takte | Musik | Bild |
|---|---|---|
| 0–8 | Klavier und Flächen, weit weg | Mondmeer (`meer.fs`) |
| 8–16 | das Filter schließt sich, der erste Walruf, dumpf die Bassdrum | Abtauchen durch Licht und Blasen (`tiefe.fs`) |
| 16–32 | der Bass setzt ein, alles öffnet sich langsam | Quallen, die mit dem Schlag schwimmen (`quallen.fs`) |
| 32–48 | das Thema, erster Höhepunkt | Schwarm aus fünftausend Fischen: Strudel, Kugel, Doppelhelix, Wal (`schwarm.fs`) |
| 48–72 | die Ruhe: Klavier, Chor und Walgesang, dann der Aufstieg | der Wal (`wal.fs`) |
| 72–104 | zweiter Höhepunkt | er bricht aus dem Meer, dass es spritzt, dreht sich und schwimmt weiter in den Himmel (`sterne.fs`) |
| 104–120 | schweben, der Anlauf zum Schluss | eine Wiese aus Licht (`schweben.fs`) |
| 120–136 | das Thema über den hellen Akkorden | drei Wale über den Wolken (`licht.fs`) |
| 136–148 | Klavier allein, A-Dur | wieder das Mondmeer: der Wal bläst, hebt die Fluke und schlägt aufs Wasser, Abspann |

Gerechnet wird in acht Aufträgen nebeneinander (`TASK_START`). Jeder nimmt sich
ein Stück des Titels und beginnt acht Takte früher, damit an der Naht Hall und
Echo schon klingen; diese acht Takte fallen danach weg. Als eigenständiges
Programm gibt es `TASK_START` nicht, dann startet die Demo sich selbst achtmal
(`--teil`).

## Die Bilder

Die Bilder hören der Musik nicht zu, sie lesen die Noten. `main.dh` fragt
dieselbe `Partitur` wie die Instrumente: wann die Bassdrum schlägt, welcher Ton
des Themas klingt, welcher Akkord liegt, wann ein Wal ruft. Als Uhr dient die
Stelle, an der die Wiedergabe gerade steht.

Jede Szene ist ein Fragment-Shader, gezeichnet mit `POSTFX`. Was alle brauchen
(Rauschen, Sterne, Lichtschäfte, der Wal, die Blende durch Licht), steht in
`gemeinsam.glsl`; `main.dh` setzt diesen Text vor jede Szene. Der Wal ist eine
Formel: ein Abstandsfeld mit Schwimmwelle, biegsamem Rücken, schlagenden Flossen
und leuchtender Zeichnung. Das Spritzwasser sind hundertfünfzig geworfene
Strahlen, die in runde Tropfen zerfallen (`gischt`).

Die Fische sind echte 3D-Körper in nur zwei Zeichenaufrufen
(`MODEL_INSTANCED`, einer für die Rümpfe, einer für die Schwanzflossen). Wo jeder schwimmt, rechnet Drachenhauch in jedem Bild neu,
und am Ende setzen sie sich an die Stellen, an denen die Haut des Wals liegt.

Sind die Bilder einer Szene langsamer als 50 je Sekunde, geht sie eine von fünf
Stufen herunter: weniger Schritte im Shader und eine kleinere Rechenauflösung.

Geprüft in `tests/pruef/beispiele/beispiel_tiefenlicht.dhtest`.
