// Die Taverne zum Drachenhauch -- die Geschichte zum Beispiel
// examples/taverne (Modul story). Knoten beginnen mit ===, Antworten mit
// ->, Befehle stehen in << >>, {gold} setzt einen Wert ein, #froh am
// Zeilenende ist eine Marke (hier: das Gesicht der Figur).

<<declare gold = 6>>
<<declare bier = 0>>
<<declare karte = false>>

=== start
<<if visits("start") = 1>>
Berta: Willkommen in der Taverne zum Drachenhauch! #froh
Berta: Setz dich, Fremder. Was darf es sein?
<<else>>
Berta: Noch etwas? #froh
<<endif>>
-> Ein Bier, bitte. (2 Gold) <<if gold >= 2>>
    <<set gold = gold - 2>>
    <<set bier = bier + 1>>
    <<if bier >= 3>>
    Berta: Das ist schon dein {bier}. Bier. Langsam, langsam! #ernst
    <<else>>
    Berta: Wohl bekomm's! #froh
    <<endif>>
-> Was gibt es Neues? <<once>>
    <<detour geruechte>>
-> Wer ist die Gestalt in der Ecke? <<if visited("geruechte") and not karte>>
    <<jump fremde>>
-> Ich gehe.
    <<jump ende>>
<<jump start>>

=== geruechte
Berta: Man sagt, im Wald hinter der Mühle schläft ein Drache. #ernst
Berta: Und die Gestalt dort in der Ecke hat eine Karte. #fluestert
<<return>>

=== fremde
<<light dunkel>>
Fremde: ... #ernst
Fremde: Du suchst den Drachen? Dann brauchst du meine Karte. #fluestert
-> Ich kaufe sie. (5 Gold) <<if gold >= 5>>
    <<set gold = gold - 5>>
    <<set karte = true>>
    <<give Karte>>
    Fremde: Ein gutes Geschäft. Für uns beide. #froh
-> Würfeln wir darum! <<if gold >= 1>>
    <<set du = dice(6)>>
    <<set sie = dice(6)>>
    <<wait 0.6>>
    Fremde: Du würfelst {du}, ich {sie}. #ernst
    <<if du > sie>>
    <<set karte = true>>
    <<give Karte>>
    Fremde: Das Glück ist mit dir. Nimm sie. #froh
    <<else>>
    <<set gold = gold - 1>>
    Fremde: Pech gehabt. Ein Gold für den Versuch. #froh
    <<endif>>
-> Lieber nicht.
    Fremde: Wie du meinst. #ernst
<<light warm>>
<<jump start>>

=== ende
<<if karte>>
Berta: Pass auf dich auf -- und bring mir eine Drachenschuppe mit! #froh
Du ziehst mit der Karte hinaus in die Nacht.
<<else>>
Berta: Komm bald wieder! #froh
Du gehst nach Hause. Der Drache schläft weiter.
<<endif>>
