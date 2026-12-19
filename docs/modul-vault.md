# Verschlüsselte Dateien: das Modul vault

Wer Kontostände, Zugangsdaten oder ein Tagebuch speichert, will nicht, dass
jeder am Rechner die Datei lesen kann. `vault` schreibt Texte und ganze
Dateien verschlüsselt hinter einem Passwort, erzeugt Passwörter und legt sie
an ihrem Verlauf vorbei in die Zwischenablage. Es ist ein
[eigenes Modul](eigene-module.md) -- eine Bibliothek, die `IMPORT "vault"`
lädt, nicht Teil der Laufzeit.

## Holen

```bash
dhrt paket suche vault
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-vault/drachenhauch-modul-vault.zip --als vault
```

Das legt die Bibliothek für alle Systeme nach `pakete/vault/`. Selbst bauen:
`cargo build --release` in
[`rust/module/vault`](../rust/module/vault/README.md) und die Bibliothek
neben das Programm legen. Gebraucht wird `dhrt` ab 2026.60.

## Schreiben und lesen

```basic
IMPORT "vault"
DIM v AS VAULT = VAULT_NEW("ein langer Satz")
VAULT_WRITE(v, "notizen.vault", "nur für mich")
VAULT_FREE(v)

TRY
    DIM w AS VAULT = VAULT_OPEN("notizen.vault", "ein langer Satz")
    PRINT VAULT_READ$(w, "notizen.vault")
CATCH e
    PRINT e      ' VAULT_OPEN: falsches Passwort
END TRY
```

`VAULT_NEW` legt einen Tresor an: einen zufälligen Schlüssel, den das
Passwort schützt. Beliebig viele Dateien können zu einem Tresor gehören.
`VAULT_OPEN` öffnet ihn an irgendeiner davon, die übrigen gehen dann ohne
weiteres Rechnen auf. Beides dauert mit Absicht eine Zehntelsekunde (siehe
unten), Schreiben und Lesen danach sind schnell.

Geschrieben wird in eine Datei daneben, die am Ende an die Stelle der alten
tritt. Fällt der Strom aus, ist die alte noch ganz.

Ganze Dateien, etwa ein PDF, gehen mit
`VAULT_ENCRYPT_FILE(v, "police.pdf", "police.vault")` hinein und mit
`VAULT_DECRYPT_FILE(v, "police.vault", "police.pdf")` wieder heraus. Das
Original bleibt liegen; wer es nicht mehr will, löscht es selbst.

## Eine Datenbank verschlüsseln

Das Modul `db` schreibt SQLite-Dateien unverschlüsselt. Eine Datenbank, die
nur verschlüsselt auf die Platte soll, lebt im Speicher
(`DB_OPEN(":memory:")`), und ihr Inhalt geht als Text durch `VAULT_WRITE`:

```basic
IMPORT "db"
IMPORT "vault"
DIM v AS VAULT = VAULT_NEW("ein langer Satz")
DIM c AS DB_CONN = DB_OPEN(":memory:")
DB_EXEC(c, "CREATE TABLE notiz (id INTEGER PRIMARY KEY, text TEXT)")
DB_EXEC(c, "INSERT INTO notiz (text) VALUES (?)", "nur für mich")

' jede Zeile als SQL: quote() maskiert, was maskiert werden muss
DIM zeilen AS ARRAY OF STRING
DIM r AS DB_RESULT = DB_QUERY(c, "SELECT 'INSERT INTO notiz VALUES (' || quote(id) || ',' || quote(text) || ')' FROM notiz")
WHILE DB_NEXT(r)
    ARRAY_PUSH(zeilen, DB_GET_STRING(r, 0))
WEND
DB_CLOSE_RESULT(r)
VAULT_WRITE(v, "notizen.vault", JOIN$(zeilen, CHR$(30)))
```

Zurück geht es mit `SPLIT$(VAULT_READ$(v, "notizen.vault"), CHR$(30))` und
einem `DB_EXEC` je Stück, in einer Transaktion.

## Das Passwort

`VAULT_CHECK_PASSWORD(v, password)` sagt, ob es stimmt -- für ein Programm,
das sich sperrt. `VAULT_IDLE_SECONDS()` sagt, wie lange niemand Maus oder
Tastatur benutzt hat; unter Linux ist das nicht zu erfahren, dann kommt -1.

`VAULT_SET_PASSWORD(v, password)` setzt ein neues. Es gilt für jede Datei,
die danach geschrieben wird. **Ältere Dateien behalten das alte**: solange
der Tresor offen ist, gehen sie auf, für sich allein aber nur mit dem alten
Passwort. Der Schlüssel dahinter bleibt derselbe. Wer das alte Passwort und
eine alte Datei hat, kommt darum auch an die neuen; ist das zu befürchten,
hilft nur ein neuer Tresor, in den alles neu geschrieben wird.

Ein vergessenes Passwort ist verloren, und mit ihm die Dateien. Es gibt
keine Hintertür. Sag das den Leuten, die dein Programm benutzen.

## Zwischenablage

```basic
IMPORT "vault"
DIM p AS STRING = VAULT_GENERATE$()      ' 20 Zeichen, mit Sonderzeichen
VAULT_COPY(p, 30)
```

`VAULT_COPY` legt den Text in die Zwischenablage und bittet das System, ihn
nicht zu merken: nicht im Verlauf von Windows (Windows+V), nicht auf anderen
Geräten, nicht in den Sammlern von macOS und KDE. Nach `seconds` Sekunden
nimmt es ihn wieder heraus, aber nur, wenn noch derselbe Text darin liegt.
Endet das Programm vorher, bleibt er liegen: vorher `VAULT_COPY_CLEAR()`
rufen.

## Wie es verschlüsselt

Aus dem Passwort macht **Argon2id** einen Schlüssel. Das kostet mit Absicht
Speicher und Zeit, damit niemand Millionen Passwörter durchprobieren kann:
`memory_mb` und `passes` in `VAULT_NEW` stellen es ein, 128 MB und drei
Durchgänge sind die Vorgabe. Ein kurzes Passwort rettet auch das nicht.
Der Schlüssel aus dem Passwort verschlüsselt nur den zufälligen des Tresors,
und der die Daten, mit **XChaCha20-Poly1305**. Ein einziges verändertes Byte,
auch im Kopf der Datei, fällt beim Lesen auf. Gerechnet wird mit den Crates
`argon2` und `chacha20poly1305` (RustCrypto); die Tests des Moduls öffnen
eine Datei, die libsodium geschrieben hat.

Was es **nicht** kann: Schlüssel und entschlüsselte Texte stehen im
Arbeitsspeicher, solange der Tresor offen ist. Gegen ein Schadprogramm auf
demselben Rechner hilft kein Passwort. Die Größe einer Datei verrät, wie viel
darin steht.

## Befehle

| Befehl | Was er tut |
|---|---|
| `VAULT_NEW(password, memory_mb = 128, passes = 3)` | ein neuer Tresor mit zufälligem Schlüssel; liefert ein `VAULT` |
| `VAULT_OPEN(path, password)` | öffnet den Tresor, zu dem eine Datei gehört |
| `VAULT_IS_FILE(path)` | ist das eine Datei eines Tresors? |
| `VAULT_MATCHES(vault, path)` | gehört sie zu diesem? |
| `VAULT_WRITE(vault, path, text)` | schreibt einen Text verschlüsselt |
| `VAULT_READ$(vault, path)` | liest ihn |
| `VAULT_ENCRYPT_FILE(vault, source, target)` | verschlüsselt eine Datei in eine andere |
| `VAULT_DECRYPT_FILE(vault, source, target)` | entschlüsselt sie |
| `VAULT_CHECK_PASSWORD(vault, password)` | stimmt das Passwort? |
| `VAULT_SET_PASSWORD(vault, password)` | ein neues, für alles danach Geschriebene |
| `VAULT_FREE(vault)` | schließt den Tresor und überschreibt seinen Schlüssel |
| `VAULT_GENERATE$(length = 20, symbols = TRUE)` | ein zufälliges Passwort ohne leicht Verwechselbares |
| `VAULT_COPY(text, seconds = 30)` | in die Zwischenablage, auf Zeit; 0 = ohne Frist |
| `VAULT_COPY_CLEAR()` | nimmt ihn sofort heraus, wenn er noch darin liegt |
| `VAULT_IDLE_SECONDS()` | so lange war niemand am Rechner, -1 = nicht zu erfahren |

## Fehler

Im gewohnten Wortlaut, deutsch, unter `DHRT_LANG=en` englisch:
`VAULT_OPEN: falsches Passwort`,
`VAULT_OPEN: das ist keine Tresor-Datei`,
`VAULT_READ$: die Datei ist beschaedigt oder veraendert`,
`VAULT_READ$: die Datei gehoert zu einem anderen Tresor`. Nach `VAULT_FREE`
meldet sich das Handle wie jedes andere.
