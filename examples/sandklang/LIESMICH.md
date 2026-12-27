# Sandklang

Eine Demo in Drachenhauch von Hans Schnorrenberger: viereinhalb Minuten
Techno, der um den Kopf wandert. **Mit Kopfhörern hören.** Drei Stimmen
kreisen um den Hörer, und die drei Lichter im Bild sind genau dort, wo man sie
hört. Wer hinter einem ist, ist nicht zu sehen, aber zu hören.

Jeder Ton und jedes Bild wird gerechnet, es gibt keine einzige Klang- oder
Bilddatei. Es geht von den Dünen durch eine Schlucht in ein Uhrwerk, auf eine
schwingende Platte, in einen Kristall und einen Dom und über ein Feld aus
Porzellan zurück in den Morgen.

Im Browser läuft sie auf https://hasoschno70.github.io/Sandklang/

```
dhrt run main.dh                     # im Vollbild, von vorn
dhrt run main.dh -- --fenster        # im Fenster
dhrt run main.dh -- --ab 80          # ab Takt 80 (der Dom)
dhrt run main.dh -- --wav sand.wav   # nur die Musik als WAV schreiben
dhrt run main.dh -- --leicht         # feste Stufe 3, für schwächere Grafikkarten
dhrt run main.dh -- --stufe 0        # feste Güte 0 (voll) bis 4
dhrt run main.dh -- --stumm          # nur die Bilder, ohne die Musik zu rechnen
dhrt run main.dh -- --messen         # am Ende Bildrate und Spitze im Mischer
```

ESC beendet, F11 schaltet das Vollbild. Beim ersten Start entsteht die Musik,
auf einem Rechner mit acht oder mehr Kernen in rund fünf Sekunden. Danach
liegt sie im Temp-Ordner (`sandklang-1.wav`, 50 MB), und es geht sofort los.
Wer an den Noten oder am Klang etwas ändert, zählt `MUSIK_STAND` in `main.dh`
weiter, sonst spielt die Demo die alte Fassung.

Zum Weitergeben als eigenständiges Programm (der Ordner `assets/shader` kommt
mit):

```
dhrt --export main.dh Sandklang/Sandklang.exe
```

## Der Raum

Ein Regler zwischen links und rechts legt einen Ton nur auf eine Linie
zwischen den Ohren. Woher ein Ton wirklich kommt, hört man an anderen Dingen,
und die rechnet `raumklang` in `raum.dh` für jede Stimme nach:

* **Laufzeit**: am abgewandten Ohr kommt der Ton bis zu 0,65 ms später an
* **Kopfschatten**: dorthin gelangen vor allem die Tiefen
* **Ohrmuschel**: was von hinten kommt, klingt dumpfer
* **Entfernung**: weiter weg ist leiser und hat mehr Hall
* **Doppler**: was vorbeifliegt, fällt dabei im Ton

Die Wege stehen in der Klasse `Wege`: Kreise, Achten und Schrauben, je
Abschnitt andere. Musik und Bild fragen dieselbe Funktion `ort`.

Dazu kommen Dinge mit festem Platz: im Uhrwerk tickt es links und rechts, das
Pendel im Bild steht auf Schlag 1 links und auf Schlag 3 rechts. Bassdrum und
Bass bleiben in der Mitte.

## Die Musik

g-Moll, 124 Schläge je Minute, 144 Takte. `klang.dh` ist das Studio aus
[Tiefenlicht](../tiefenlicht/LIESMICH.md) (Oszillatoren, Filter, Hall, Echo,
Kompressor, Limiter), `stueck.dh` das Stück: die Noten (`Partitur`) und die
Instrumente (`Spieler`).

| Licht | Stimme |
|---|---|
| Gold | eine Glocke mit dem Thema, sechzehn Takte lang |
| Türkis | eine gezupfte Figur aus zwölf Schritten; gegen die sechzehn des Takts verschiebt sie sich und klingt erst nach drei Takten wieder gleich |
| Rosa | eine singende Stimme in langen Noten |

Der Takt steckt in der Musik, nicht im Bild: keine Szene bekommt die Bassdrum
zu sehen, nichts zuckt oder pumpt. Die Lichter leuchten auf, wenn ihre Stimme
klingt, und verklingen mit ihr.

| Takte | Musik | Bild |
|---|---|---|
| 0–16 | Wind, die Stimmen einzeln | Dünen in der Abendsonne (`duenen.fs`) |
| 16–32 | Bass und Schlagzeug | eine Schlucht aus Sandstein (`schlucht.fs`) |
| 32–48 | das Thema, erster Höhepunkt | ein Uhrwerk aus Messing und Kupfer (`uhrwerk.fs`) |
| 48–64 | karg | die Platte, auf der sich der Sand ordnet (`platte.fs`) |
| 64–80 | die Ruhe | im Inneren eines Kristalls (`geode.fs`) |
| 80–104 | zweiter Höhepunkt | der Dom (`dom.fs`) |
| 104–128 | treibend, ab 112 noch einmal das Thema | ein Feld aus Porzellansäulen (`saeulen.fs`) |
| 128–144 | Ausklang | wieder die Dünen, am Morgen, Abspann |

## Die Bilder

Jede Szene ist ein Fragment-Shader, gezeichnet mit `POSTFX`. Was alle brauchen
(Rauschen, die drei Lichter, die Blende, die Schrift), steht in
`gemeinsam.glsl`; `main.dh` setzt diesen Text vor jede Szene.

**Die Platte** ist ein Versuch und kein gemaltes Bild. Ernst Chladni streute
1787 Sand auf eine Metallplatte und strich sie mit dem Geigenbogen an. Hier
hüpfen 60.000 Körner, jedes umso weiter, je stärker die Platte unter ihm
schwingt. Mehr wissen sie nicht; die Figuren entstehen, weil sie dort liegen
bleiben, wo es still ist. Das rechnet Drachenhauch, der Shader zeigt nur, wo
sie liegen.

**Der Kristall** wird nicht abgetastet, sondern ausgerechnet: 460 Körper aus
je 13 Ebenen. Das Licht geht hinein, spiegelt innen bis zu viermal und kommt
wieder heraus.

**Der Dom** ist ein Fraktal: neunmal falten und an einer Kugel spiegeln.

Sind die Bilder einer Szene langsamer als 50 je Sekunde, geht sie eine von
fünf Stufen herunter: weniger Schritte im Shader und eine kleinere
Rechenauflösung.

Geprüft in `tests/pruef/beispiele/beispiel_sandklang.dhtest`.
