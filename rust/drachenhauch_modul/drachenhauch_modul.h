/* Eigene Module fuer Drachenhauch in C -- dieselbe Schnittstelle wie die
 * Crate drachenhauch_modul (src/lib.rs, dort die Erklaerungen).
 * Schnittstelle 1 (DH_ABI). docs/eigene-module.md */
#ifndef DRACHENHAUCH_MODUL_H
#define DRACHENHAUCH_MODUL_H

#include <stddef.h>
#include <stdint.h>

#define DH_ABI 1

enum { DH_NIL = 0, DH_BOOLEAN = 1, DH_INTEGER = 2, DH_FLOAT = 3, DH_STRING = 4, DH_ANDERES = 5 };

typedef struct DhArg {
    uint32_t typ;
    uint32_t _frei;
    int64_t ganz;
    double zahl;
    const uint8_t *text;   /* UTF-8, ohne Null, gueltig fuer den Aufruf */
    size_t laenge;
} DhArg;

typedef struct DhRuf DhRuf;

typedef struct DhApi {
    uint32_t abi;
    void (*gib_ganz)(DhRuf *, int64_t);
    void (*gib_zahl)(DhRuf *, double);
    void (*gib_bool)(DhRuf *, int32_t);
    void (*gib_text)(DhRuf *, const uint8_t *, size_t);
    void (*gib_handle)(DhRuf *, uint32_t art, void *zeiger);
    void *(*handle)(DhRuf *, size_t stelle, uint32_t art);
    int32_t (*handle_frei)(DhRuf *, size_t stelle, uint32_t art);
    void (*fehler)(DhRuf *, const uint8_t *, size_t);
    void (*fehler_typ)(DhRuf *, size_t stelle, const uint8_t *was, size_t laenge);
} DhApi;

typedef int32_t (*DhBefehlFn)(const DhApi *, DhRuf *, const DhArg *, size_t);

typedef struct DhBefehl {
    const char *name;
    const char *signatur;
    DhBefehlFn rufen;
} DhBefehl;

typedef struct DhArt {
    const char *name;
    const char *frei_befehl;
    void (*frei)(void *);
} DhArt;

typedef struct DhModul {
    uint32_t abi;
    const char *name;
    const DhBefehl *befehle;
    size_t n_befehle;
    const DhArt *arten;
    size_t n_arten;
} DhModul;

/* Der Einstieg, den die Laufzeit sucht. */
const DhModul *dh_modul_v1(void);

#endif
