# Laternenwald

Ein kleines Jump-and-Run in sechs Leveln: Eine Laternenwärterin zündet im
Nachtwald die Laternen an, sammelt Lichter und weicht Igeln, Fröschen und
Nachtfaltern aus. In der Windmühle wohnt eine Kröte, die den Schlüssel hat und ihn erst nach drei Phasen hergibt.
Bewegung, Plattformen, Gegner und Türen rechnet das eigene Modul `hop`
([rust/module/hop](../../rust/module/hop/README.md)).

```
dhrt paket hole
dhrt run main.dh
```

`dhrt paket hole` holt das Modul nach `pakete/hop/` (es steht in
`paket.json`). Wer es selbst baut: `cargo build --release` in
`rust/module/hop` und die Bibliothek (`hop.dll`, `libhop.so`,
`libhop.dylib`) zusammen mit `view.dh` nach `pakete/hop/` legen.

* **Pfeile oder A/D:** laufen; hoch und runter auf der Leiter und im Wasser.
* **Leertaste oder W:** springen. Wer gedrückt hält, springt höher.
* **Runter + Leertaste:** durch ein Brett nach unten.
* **Runter im Sprung:** stampfen. Das zerschlägt Kisten am Boden.
* **Hoch vor einer Höhle:** hindurch zum anderen Ende.
* **An einer Kante:** Springen oder Hoch zieht hinauf, Runter lässt los.
* **Eine Ranke** greift man im Sprung. Links und rechts holen Schwung, hoch und
  runter klettern, Springen lässt los.
* **Eine Feder** schenkt einen zweiten Sprung, eine **Muschel** mehr Atem, ein
  **Herz** ein Leben, eine **Beere** macht für kurze Zeit schnell. Mit einer
  **Pusteblume** schwebt, wer Springen gedrückt hält.
* **Im Umhang** rollt sie sich ein: im Lauf Runter drücken. Bergab wird sie immer
  schneller, rollt Gegner um, bricht Kisten und fliegt über Schanzen. Im Stehen Runter
  halten, Springen tippen und loslassen: Sie saust los.
* **Im Wasser** wird die Luft knapp. Aufsteigende Blasen geben neue.
* **Morsche Äste** fallen, kurz nachdem man daraufsteht.
* **Vor dem Nebel** fährt das Bild von selbst weiter. Wer nicht mitkommt, den drückt es
  an die Wand.
* **Eine Glocke** lässt für fünf Sekunden Lichtstege erscheinen.
* **Nebelstege** tragen nur, solange sie leuchten.
* **Steine** schiebt, wer dagegenläuft. Runter + X hebt einen auf oder stellt ihn
  ab, X wirft ihn.
* **X oder K:** die Laterne schwenken, gegen Gegner und Kisten. Auf die
  meisten kann man auch springen, auf Igel und Disteln nicht.
* **Auf Stelzen** ist sie größer. Der nächste Treffer kostet dann die Stelzen statt
  eines Lebens.
* **Glut** lässt die Laterne beim Schwenken Funken werfen, zehnmal.
* **Spinnen** hängen an der Decke und lassen sich fallen, wenn man darunter steht.
* **Schnecken** ziehen sich nach einem Sprung ins Haus zurück. Wer dagegenläuft,
  kickt es weg. Es wirft Gegner um und kommt von der Wand zurück, zweimal, dann bleibt es liegen.
* **Das Wetter** (Regen, Schnee, Laub, Nebel) steht bei jedem Level in `wald.hop`.
* **Ein Treffer** kostet erst die Lichter. Sie fliegen umher, und wer schnell ist,
  sammelt einige wieder ein, bevor sie verlöschen.
* **Im Ring aus Holz** am Rollberg fährt sie einmal herum, wenn sie schnell genug ist.
  Dort stürzt der erste Hang einmal steil ab, und in der Grube am Ende liegt ein
  **hohler Stamm**: Wer hineinfällt, den schießt Springen schräg hinauf.
* **Das Förderrad** im Steinbruch trägt sie in seinen Körben über die Grube.
* **Die Wippe** in der Schlucht kippt zu der Seite, auf der sie steht.
* **Ein Reh** wartet vor dem Nebel. Wer es berührt, reitet schneller und springt
  weiter, bis ein Treffer es verscheucht.
* **Der Mühlbach** unter den Planken steigt und fällt: Wer bei Flut hineinfällt,
  schwimmt.
* **Vom letzten Hügel** am Waldrand fällt der Weg flach ab, über vier Kacheln
  je Stufe.
* **Drei Verstecke** liegen hinter Wänden, durch die man hindurchgehen kann.
* **C oder L:** die Ranke schräg nach vorn oben werfen. Sie greift in die erste
  Wand oder Decke, und die Wärterin hängt daran wie an jeder Ranke.
* **Mehrere Tritte in Folge,** ohne den Boden zu berühren, zählt das Bild mit (x2, x3 …).
* **Die Karte des Walds** kommt nach jedem Level. Pfeile wandern, Leertaste geht
  hinein. Jedes geschaffte Level öffnet die Wege, die von ihm fortführen.
* **R:** zurück zur letzten Laterne.
* **Gamepad:** Kreuz oder Stick, A springt, X schwenkt, Y wirft die Ranke.
* **2:** zu zweit spielen, jederzeit. Dann lenken A/D/W/S, Leertaste und X die
  Wärterin, die Pfeile, Eingabe, die rechte Umschalttaste und die rechte Strg-Taste
  (oder das Gamepad) ihren Lehrling. Laufen sie auseinander, teilt sich das Bild. Wer fällt, kommt zum anderen.

Figur, Gegner und Level stehen in `wald.hop`. Ein Level ist ein Bild aus
Zeichen: `#` Erde, `/` und `\` Schrägen, `=` Bretter, `o` ein Licht. Zum
Ausprobieren reicht es, dort Zahlen oder Zeichen zu ändern.

Der schnellste Lauf durch ein Level läuft beim nächsten Mal als Geist mit. Er
steht in `laternenwald.save`, ebenso, welche Level geschafft sind; löschen fängt
von vorn an. Die Karte steht als `world wald` am Ende von `wald.hop`.

`main.dh` liest die Tasten, zeichnet und entscheidet, was ein Ereignis
bedeutet: Die Feder gibt der Figur mit `HOP_SET` einen zweiten Sprung in der
Luft, ein besiegter Gegner zerstäubt in Funken.
