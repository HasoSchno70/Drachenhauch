# Encrypted files: the vault module

If you store account balances, logins or a diary, you do not want everyone at
the computer to be able to read the file. `vault` writes texts and whole
files encrypted behind a password, generates passwords and puts them on the
clipboard past its history. It is a [module of its own](eigene-module.md) --
a library that `IMPORT "vault"` loads, not part of the runtime.

## Getting it

```bash
dhrt paket suche vault
dhrt paket hole https://github.com/HasoSchno70/Drachenhauch/releases/download/modul-vault/drachenhauch-modul-vault.zip --als vault
```

This puts the library for all systems into `pakete/vault/`. To build it
yourself, run `cargo build --release` in
[`rust/module/vault`](../../rust/module/vault/README.md) and put the library
next to the program. It needs `dhrt` 2026.60 or later.

## Writing and reading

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

`VAULT_NEW` creates a vault: a random key that the password protects. Any
number of files can belong to one vault. `VAULT_OPEN` opens it with any of
them, and the others then open without further computing. Both take a tenth of
a second on purpose (see below); writing and reading after that is fast.

Writing goes to a file next to the target that replaces the old one at the
end. If the power fails, the old one is still whole.

Whole files, such as a PDF, go in with
`VAULT_ENCRYPT_FILE(v, "police.pdf", "police.vault")` and come out with
`VAULT_DECRYPT_FILE(v, "police.vault", "police.pdf")`. The original stays;
delete it yourself if you no longer want it.

## Encrypting a database

The `db` module writes SQLite files unencrypted. A database that should only
reach the disk encrypted lives in memory (`DB_OPEN(":memory:")`), and its
content goes through `VAULT_WRITE` as text:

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

The way back is `SPLIT$(VAULT_READ$(v, "notizen.vault"), CHR$(30))` and one
`DB_EXEC` per piece, in a transaction.

## The password

`VAULT_CHECK_PASSWORD(v, password)` says whether it is right -- for a program
that locks itself. `VAULT_IDLE_SECONDS()` says how long nobody has used the
mouse or keyboard; on Linux there is no way to know, and it returns -1.

`VAULT_SET_PASSWORD(v, password)` sets a new one. It applies to every file
written afterwards. **Older files keep the old one**: they open while the
vault is open, but on their own only with the old password. The key behind it
stays the same. Whoever has the old password and an old file can therefore
read the new ones too; if that is a concern, only a new vault helps, with
everything written again.

A forgotten password is lost, and the files with it. There is no back door.
Tell the people who use your program.

## Clipboard

```basic
IMPORT "vault"
DIM p AS STRING = VAULT_GENERATE$()      ' 20 Zeichen, mit Sonderzeichen
VAULT_COPY(p, 30)
```

`VAULT_COPY` puts the text on the clipboard and asks the system not to
remember it: not in the history of Windows (Windows+V), not on other devices,
not in the collectors of macOS and KDE. After `seconds` seconds it takes it
out again, but only if the same text is still there. If the program ends
earlier, the text stays: call `VAULT_COPY_CLEAR()` first.

## How it encrypts

**Argon2id** turns the password into a key. That costs memory and time on
purpose, so that nobody can try millions of passwords: `memory_mb` and
`passes` in `VAULT_NEW` set it, 128 MB and three passes are the default. Even
that does not save a short password. The key from the password encrypts only
the vault's random one, and that encrypts the data, with
**XChaCha20-Poly1305**. A single changed byte, even in the file's header, is
noticed on reading. The work is done by the crates `argon2` and
`chacha20poly1305` (RustCrypto); the module's tests open a file that
libsodium wrote.

What it can **not** do: keys and decrypted texts are in memory as long as the
vault is open. No password helps against malware on the same computer. The
size of a file shows how much is in it.

## Commands

| Command | What it does |
|---|---|
| `VAULT_NEW(password, memory_mb = 128, passes = 3)` | a new vault with a random key; returns a `VAULT` |
| `VAULT_OPEN(path, password)` | opens the vault a file belongs to |
| `VAULT_IS_FILE(path)` | is this a file of a vault? |
| `VAULT_MATCHES(vault, path)` | does it belong to this one? |
| `VAULT_WRITE(vault, path, text)` | writes a text encrypted |
| `VAULT_READ$(vault, path)` | reads it |
| `VAULT_ENCRYPT_FILE(vault, source, target)` | encrypts one file into another |
| `VAULT_DECRYPT_FILE(vault, source, target)` | decrypts it |
| `VAULT_CHECK_PASSWORD(vault, password)` | is this the password? |
| `VAULT_SET_PASSWORD(vault, password)` | a new one, for everything written afterwards |
| `VAULT_FREE(vault)` | closes the vault and wipes its key |
| `VAULT_GENERATE$(length = 20, symbols = TRUE)` | a random password without easily confused characters |
| `VAULT_COPY(text, seconds = 30)` | to the clipboard, for a while; 0 = no limit |
| `VAULT_COPY_CLEAR()` | takes it out now if it is still there |
| `VAULT_IDLE_SECONDS()` | how long nobody was at the computer, -1 = unknown |

## Errors

In the usual wording, German, or English with `DHRT_LANG=en`:
`VAULT_OPEN: wrong password`, `VAULT_OPEN: this is not a vault file`,
`VAULT_READ$: the file is damaged or was tampered with`,
`VAULT_READ$: the file belongs to another vault`. After `VAULT_FREE` the
handle reports itself like any other.
