# Stabilität

Drachenhauch erscheint oft in einer neuen Fassung, meist mehrmals im Monat
(`2026.51`, `2026.52` …). Damit ein Programm, das heute läuft, auch mit den
späteren läuft, gelten seit 2026.52 diese Zusagen. Was sich in jeder Fassung
für bestehende Programme geändert hat, steht im
[Änderungsprotokoll](aenderungen.md).

## Was fest ist

| Was | Zusage |
|---|---|
| Sprache | Schlüsselwörter, Typen, Operatoren und ihre Bedeutung bleiben. Ein Programm, das heute übersetzt, übersetzt auch mit der nächsten Fassung -- bis auf die Fälle unter [Wenn doch etwas bricht](#wenn-doch-etwas-bricht). |
| Befehlsnamen | Kein Befehl verschwindet. Bekommt einer nach der [Leitlinie](builtins-namen.md) einen neuen Namen, gilt der alte weiter, ohne Ablaufdatum. |
| Argumente | Was ein Befehl heute nimmt, nimmt er weiter. Neue Parameter kommen hinten dazu und sind optional. |
| Parameternamen | Die Namen für benannte Argumente (`CIRCLE(x: 10, y: 20, r: 5)`) bleiben, wie sie sind. |
| Dateien | Was ein Programm schreibt (Spielstände mit `save`, Formulare `.dhform`, Projekte des Studios), liest auch jede spätere Fassung. |
| Eigene Module | Die Schnittstelle für [eigene Module](eigene-module.md) hat eine eigene Fassung (`ABI` = 4, Crate `drachenhauch_modul`). Ein Modul, das heute lädt, lädt mit jeder späteren Fassung: die Schnittstelle wächst nur hinten an, und eine Laufzeit lädt jedes Modul für ihre oder eine ältere Fassung. |
| Exportierte Programme | Sie tragen ihre Laufzeit in sich und laufen weiter, gleich, was danach erscheint. |
| Kommandozeile | `dhrt run`, `dhrt --export`, `dhrt --check`, `dhrt test` und ihre Schalter bleiben. Eine Vorgabe ändert sich nur, wenn das Ergebnis dasselbe tut (seit 2026.52 exportiert `dhrt --export` mit der kleinsten passenden Laufzeit; `--schlank` geht weiter, `--voll` nimmt die ganze). |

## Was sich ändern darf

| Was | Warum |
|---|---|
| Wortlaut und Sprache von Meldungen | Meldungen werden genauer, und dhrt spricht die Sprache des Systems. Was ein Programm in einer `CATCH`-Variable sieht, ist davon unabhängig immer deutsch; trotzdem prüft ein Programm nicht auf den genauen Text. |
| Neue Warnungen | `dhrt --check` und der Editor finden mit jeder Fassung mehr. Eine Warnung hält kein Programm an. |
| Aussehen | Themen, Abstände und Farben der gui, der IDE und des Studios. |
| Vorübersetzter Bytecode (`.dhc`) | Er gehört zu seiner Fassung und trägt sie (seit 2026.52); eine andere Fassung weist ihn mit einer Meldung ab, statt ihn still anders auszuführen. Nach einem Update neu übersetzen. |
| Einstellungen der Werkzeuge | `ide.json`, `studio.json` und ihre Verwandten. |

## Wenn doch etwas bricht

Einen Fehler, der bisher still falsch rechnete, meldet eine neue Fassung --
lieber ein klarer Abbruch als ein falsches Ergebnis. Solche Änderungen nennt
jede Fassung in ihren Notizen ganz oben, unter „Was sich für bestehende
Programme ändert“, gesammelt im [Änderungsprotokoll](aenderungen.md).

## Fassungsnummern

Jahr und laufende Nummer (`2026.52`). Haupt- und Nebenversionen gibt es
nicht: jede Fassung hält die Zusagen oben, also braucht es keine Nummer, die
einen Bruch ankündigt.

## Takt und Vorschau

Ab 2027 erscheint eine stabile Fassung **je Vierteljahr** (März, Juni,
September, Dezember), und die Nummer zählt jedes Jahr neu: auf 2026.62
folgt 2027.1, dann 2027.2 und so weiter. Eine Mindestfassung (`"dhrt": ">=
2026.62"` in einer `paket.json`) vergleicht Jahr und Nummer als Zahlen, 2027.1
ist also neuer als 2026.62. Nur eine Sicherheitslücke oder ein schwerer
Fehler bekommt eine Fassung außer der Reihe, mit der nächsten Nummer.

Wer das Neueste will, nimmt die **[Vorschau](https://github.com/HasoSchno70/Drachenhauch/releases/tag/vorschau)**:
jede Woche aus dem aktuellen Stand gebaut, dieselben Pakete unter festen
Namen (`Drachenhauch-IDE-Setup-vorschau.exe` …). Sie trägt die Nummer der
letzten stabilen Fassung und enthält alles von ihr und mehr;
`dhrt --version` nennt Datum und Commit (`dhrt 2026.62 (Vorschau
20261215.a1b2c3d)`). Für die Vorschau gelten die Zusagen oben noch nicht:
was in ihr neu ist, kann sich bis zur nächsten Fassung ändern. Bytecode
(`.dhc`) einer Vorschau läuft nur mit genau diesem Bau.

Das Handbuch auf der Website und die Spielwiese zeigen die letzte stabile
Fassung. Ein eigenes Modul, das Neues aus der Laufzeit braucht, wird gegen
die Vorschau geprüft und erst mit der nächsten Fassung veröffentlicht.
