# Pakete: Bibliotheken holen und teilen

Eine Bibliothek ist ein Ordner mit `.dh`-Dateien. `dhrt paket` holt sie in
dein Projekt, merkt sich, welche Fassung es war, und holt auf einem anderen
Rechner genau dieselbe wieder.

```bash
dhrt paket hole github:hans/spielkiste@1.2
```

```basic
IMPORT "spielkiste/vektor.dh"
```

## Woher Pakete kommen

Es gibt keinen eigenen Server. Ein Paket kommt von dort, wo es ohnehin liegt:

| Quelle | Bedeutung |
|---|---|
| `github:nutzer/repo@stand` | das ZIP, das GitHub für einen Tag, Zweig oder Commit ausliefert |
| `https://beispiel.de/kiste.zip` | ein beliebiges ZIP |
| `https://beispiel.de/hilfe.dh` | eine einzelne Datei |
| `../libs/werkzeug` | ein lokaler Ordner (relativ zum Projekt) |
| `../libs/werkzeug.zip` | ein lokales ZIP |
| `github:nutzer/repo@stand#ordner/pfad` | nur dieser Ordner der Quelle -- so liegen mehrere Pakete in einem Repository |

**Der Stand ist Pflicht.** `github:hans/spielkiste` ohne `@…` ist ein
Fehler: „der neueste Stand“ wäre morgen ein anderer. Am besten nimmt man
einen Tag (`@1.2`); ein Zweig (`@main`) geht, wandert aber weiter.

Liegt im ZIP alles in einem einzigen Oberordner (so liefert GitHub,
`spielkiste-1.2/`), fällt dieser Ordner weg.

## Wo sie landen

Im Projekt, in `pakete/<name>/` neben der Datei `paket.json`. Jedes Projekt
hat damit seine eigenen Fassungen. `<name>` ist der letzte Teil der Quelle;
mit `--als` wählt man einen anderen:

```bash
dhrt paket hole ../libs/werkzeug --als wz
```

`IMPORT` sucht nach der Datei neben dem Programm in `pakete/`, von der
importierenden Datei aus nach oben. Die genaue Reihenfolge steht in der
[Sprachreferenz](sprache.md#wo-gesucht-wird); kurz:

1. neben der importierenden Datei (eine eigene Kopie gewinnt immer),
2. `pakete/` von dort aus nach oben,
3. `DHRT_PATH`, dann die Bibliothek im Benutzerordner.

## Die zwei Dateien

**`paket.json`** sagt, was das Projekt braucht. Man kann sie von Hand
lesen und ändern:

```json
{
  "name": "mein-spiel",
  "pakete": {
    "spielkiste": "github:hans/spielkiste@1.2",
    "wz": "../libs/werkzeug"
  }
}
```

**`paket.lock.json`** hält fest, was tatsächlich geholt wurde: die Quelle,
die Adresse und eine **SHA-256-Prüfsumme über den Inhalt**. Kommt beim
nächsten Holen etwas anderes an (ein Tag wurde verschoben, ein Server
liefert etwas Fremdes, eine lokale Bibliothek wurde geändert), ist das ein
Fehler, und das alte Paket bleibt stehen. Wer den neuen Inhalt will:

```bash
dhrt paket hole --erneuern
```

Die Prüfsumme geht über die Dateien, nicht über die Bytes des ZIPs. Packt
ein Server dasselbe neu, schlägt sie also nicht an.

Beide Dateien gehören ins Repository. `pakete/` kann man mit
hineinnehmen oder weglassen; mit der Sperrdatei holt `dhrt paket hole`
genau dasselbe wieder.

## Befehle

| Befehl | Wirkung |
|---|---|
| `dhrt paket hole` | alles aus `paket.json` holen, gegen die Sperrdatei geprüft |
| `dhrt paket hole --erneuern` | dasselbe, neuen Inhalt annehmen |
| `dhrt paket hole <quelle> [--als name]` | ein Paket dazunehmen |
| `dhrt paket entferne <name>` | aus beiden Dateien und aus `pakete/` nehmen |
| `dhrt paket liste` | was das Projekt hat, mit Prüfsumme |
| `dhrt paket neu [name]` | eine leere `paket.json` anlegen |
| `dhrt paket suche [wort ...]` | im Verzeichnis der Pakete suchen (ohne Wort: alle) |

Das Projekt ist der nächste Ordner mit `paket.json`, vom Arbeitsordner aus
nach oben gesucht. Mit `dhrt paket -C <ordner> ...` gilt `<ordner>` als
Arbeitsordner (wie bei git) -- so ruft die IDE es auf.

## Das Verzeichnis der Pakete

Welche Pakete es gibt, steht in einer Datei dieses Repositorys,
[`bibliotheken/verzeichnis.json`](../bibliotheken/verzeichnis.json): Name,
Quelle mit festem Stand, Beschreibung deutsch und englisch, Stichworte und
die kleinste Fassung, die ein Paket braucht. Die Website zeigt sie als
[Paketverzeichnis](https://hasoschno70.github.io/Drachenhauch/de/paketverzeichnis.html),
und `dhrt paket suche` durchsucht sie:

```bash
dhrt paket suche menü
```

Je Treffer eine Zeile mit Name und Beschreibung, darunter der Befehl, der
es holt (`dhrt paket hole github:HasoSchno70/Drachenhauch@v2026.55#bibliotheken/menu`).

Alle Wörter müssen passen (Name, Beschreibung, Stichworte; ohne Groß und
klein). Heißt ein Paket anders als seine Quelle, steht `--als name` im
Befehl. Gelesen wird die Datei aus dem Repository im Netz; `--verzeichnis
<datei oder adresse>` oder die Umgebungsvariable `DHRT_PAKETVERZEICHNIS`
nennen eine andere, etwa eine eigene Liste ohne Netz.

Ein Paket eintragen: ein Pull Request, der einen Eintrag in
`verzeichnis.json` ergänzt, oder ein Vorschlag in den
[Discussions](https://github.com/HasoSchno70/Drachenhauch/discussions/categories/show-and-tell).
Einen eigenen Server gibt es nicht -- die Datei ist das Verzeichnis.

## Welche Fassung ein Paket braucht

Ein Paket, das einen neueren Befehl benutzt, nennt in seiner `paket.json`
die kleinste Fassung, mit der es läuft:

```json
{"name": "spielkiste", "dhrt": ">= 2026.56"}
```

Eine ältere Laufzeit holt es dann nicht, und `IMPORT` meldet es mit beiden
Nummern („das Paket 'spielkiste' braucht dhrt >= 2026.56, diese Laufzeit
ist 2026.55“), statt dass das Programm später an einem Befehl scheitert,
den es noch nicht gibt. Erlaubt ist nur die kleinste Fassung (`>=` oder die
bloße Nummer); Bereiche zwischen Paketen gibt es nicht.

Ein Paket mit einem eigenen Modul nennt dort außerdem seine Beilagen
(`"beilagen": ["gtk4"]`) -- Ordner und Dateien, die `dhrt --export` neben
die Exe legt ([eigene Module](eigene-module.md#beilagen)).

## In der IDE

**Datei → Pakete des Projekts** (Strg+Alt+P) zeigt, was das Projekt hat, und
holt, erneuert und entfernt Pakete über dieselben Befehle. Umbauten über das
ganze Projekt (Umbenennen, Ersetzen) und die Projektsuche lassen `pakete/`
aus: was dort liegt, überschreibt das nächste Holen. Einzelheiten im
[Handbuch der IDE](ide.md).

## Pakete zum Anfangen

Im Ordner [`bibliotheken/`](../bibliotheken/) dieses Repositorys liegen
Pakete, die man mit `#ordner` holt:

| Paket | Was es tut |
|---|---|
| `highscores` | eine Bestenliste in einer Datei: einsortieren, abschneiden, speichern, zeichnen |
| `menu` | ein Titel- oder Pausenmenü: Pfeile oder W/S wählen, Enter nimmt, Escape bricht ab |
| `dialogbox` | ein Textkasten, der Buchstabe für Buchstabe tippt, umbricht und Seite für Seite blättert |

```bash
dhrt paket hole github:HasoSchno70/Drachenhauch@main#bibliotheken/highscores
```

```basic
IMPORT "highscores/highscores.dh"
DIM best AS Highscores = NEW Highscores("best.txt", 10)
IF best.Qualifies(1200) THEN PRINT best.Add("Ada", 1200)
```

`@main` ist der neueste Stand; wer ihn festhalten will, nimmt den Tag einer
Fassung (`@v2026.53` und später). Jedes Paket beschreibt sich in seiner
`README.md`. Eine eigene Bibliothek für diese Liste: ein Pull Request mit
einem Ordner unter `bibliotheken/` samt Prüffall in
`tests/pruef/werkzeugkette/bibliotheken.dhtest`, oder ein eigenes Repository
und ein Eintrag im [Verzeichnis](#das-verzeichnis-der-pakete).

## Ein eigenes Paket anbieten

Ein Ordner mit `.dh`-Dateien genügt, am besten ein Repository mit Tags.
Braucht das Paket selbst Pakete, bekommt es eine eigene `paket.json`.
`dhrt paket hole` holt sie in **sein** `pakete/`, und dort findet das Paket
sie zuerst, auch wenn das Projekt eine andere Fassung desselben Pakets hat.

Ein Paket kann auch ein eigenes Modul in Rust sein -- Befehle, die sich wie
eingebaute verhalten, als Bibliothek im Paket ([eigene-module.md](eigene-module.md)).

Ein lokaler Pfad in dieser `paket.json` gilt ab dem Ordner, aus dem das
Paket kam. Ein heruntergeladenes Paket kann nicht auf lokale Pfade
verweisen. Ein Kreis (A braucht B, B braucht A) ist ein Fehler.

## Sicherheit

Beim Holen wird **nichts ausgeführt**: kein Installationsskript, kein Bau.
Entpackt wird so, dass kein Eintrag aus seinem Ordner herauskommt (kein
`..`, keine absoluten Pfade).

Ein Paket ist aber fremder Code: Beim Laufen darf es alles, was ein
Drachenhauch-Programm darf, also Dateien schreiben und ins Netz gehen.
Die Prüfsumme schützt davor, dass sich ein Paket zwischen zwei
Holvorgängen ändert, nicht vor einem bösartigen Original. Hol Pakete von
Quellen, denen du traust.

## Export

`dhrt --export` übersetzt das Programm samt aller Importe. Pakete stecken
damit in der fertigen Datei, und auf dem Zielrechner braucht es weder
`pakete/` noch `dhrt paket`.

## Warum es so gebaut ist

Die Entscheidungen (kein Server, Pakete im Projekt, Prüfsumme über den
Inhalt) und was bewusst fehlt, stehen im [Entwurf](intern/entwurf-pakete.md).
