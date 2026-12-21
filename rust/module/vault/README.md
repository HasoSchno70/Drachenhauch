# vault -- encrypted files behind a password / verschlüsselte Dateien hinter einem Passwort

A module of its own (native library), not part of the runtime: it writes
texts and whole files encrypted behind one password, generates passwords and
puts them on the clipboard past its history. Argon2id turns the password into
a key, XChaCha20-Poly1305 encrypts; a changed file is an error, never wrong
data.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: es schreibt Texte
und ganze Dateien verschlüsselt hinter einem Passwort, erzeugt Passwörter und
legt sie an ihrem Verlauf vorbei in die Zwischenablage. Argon2id macht aus
dem Passwort einen Schlüssel, XChaCha20-Poly1305 verschlüsselt; eine
veränderte Datei ist ein Fehler, nie falsche Daten.

```basic
IMPORT "vault"
DIM v AS VAULT = VAULT_NEW("ein langer Satz")
VAULT_WRITE(v, "notizen.vault", "nur für mich")

DIM w AS VAULT = VAULT_OPEN("notizen.vault", "ein langer Satz")
PRINT VAULT_READ$(w, "notizen.vault")
```

| Command / Befehl | |
|---|---|
| `VAULT_NEW(password, memory_mb = 128, passes = 3) AS VAULT` | a new vault with a random key / ein neuer Tresor |
| `VAULT_OPEN(path, password) AS VAULT` | the vault a file belongs to / der Tresor zu einer Datei |
| `VAULT_IS_FILE(path)`, `VAULT_MATCHES(vault, path)` | a file of a vault? of this one? / von einem Tresor? von diesem? |
| `VAULT_WRITE(vault, path, text)`, `VAULT_READ$(vault, path)` | a text / ein Text |
| `VAULT_ENCRYPT_FILE(vault, source, target)`, `VAULT_DECRYPT_FILE(vault, source, target)` | a file / eine Datei |
| `VAULT_CHECK_PASSWORD(vault, password)`, `VAULT_SET_PASSWORD(vault, password)` | check, change / prüfen, ändern |
| `VAULT_FREE(vault)` | wipes the key from memory / überschreibt den Schlüssel im Speicher |
| `VAULT_GENERATE$(length = 20, symbols = TRUE)` | a random password / ein zufälliges Passwort |
| `VAULT_COPY(text, seconds = 30)`, `VAULT_COPY_CLEAR()` | clipboard, for a while / Zwischenablage, auf Zeit |
| `VAULT_IDLE_SECONDS()` | how long nobody used this computer / so lange war niemand am Rechner |

Manual / Handbuch: [deutsch](../../../docs/modul-vault.md), [English](../../../docs/en/modul-vault.md).
Build / Bauen: `cargo build --release`. License / Lizenz: MIT OR Apache-2.0.
