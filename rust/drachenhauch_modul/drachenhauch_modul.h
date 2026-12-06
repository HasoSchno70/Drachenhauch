/* Eigene Module fuer Drachenhauch in C -- dieselbe Schnittstelle wie die
 * Crate drachenhauch_modul (src/lib.rs, dort die Erklaerungen).
 * Schnittstelle 4 (DH_ABI). docs/eigene-module.md */
#ifndef DRACHENHAUCH_MODUL_H
#define DRACHENHAUCH_MODUL_H

#include <stddef.h>
#include <stdint.h>

#define DH_ABI 4

enum { DH_NIL = 0, DH_BOOLEAN = 1, DH_INTEGER = 2, DH_FLOAT = 3, DH_STRING = 4, DH_ANDERES = 5,
       DH_FELD = 6, DH_MAP = 7, DH_BYTES = 8, DH_FUNKTION = 9 /* ab Schnittstelle 2 */,
       DH_HANDLE = 10 /* ab 3, nur an rufen/rufen_gehalten: ganz = Nummer, _frei = Art */ };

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
    /* ab Schnittstelle 2 (abi >= 2): ein Ereignis, aus jedem Faden; mit
       leerer Art (art_laenge 0) legt dhrt ab 2026.57 nichts ab und weckt
       nur ein Programm, das in FLIP wartet (WINDOW_WAIT_EVENTS) */
    int32_t (*melden)(const uint8_t *modul, size_t modul_laenge, const uint8_t *art, size_t art_laenge,
                      const uint8_t *daten, size_t daten_laenge);
    int32_t (*element)(DhRuf *, size_t stelle, size_t i, DhArg *aus);
    int32_t (*schluessel)(DhRuf *, size_t stelle, size_t i, DhArg *aus);
    void (*gib_feld)(DhRuf *, uint32_t typ, const DhArg *werte, size_t n);
    void (*gib_map)(DhRuf *, uint32_t typ, const DhArg *schluessel, const DhArg *werte, size_t n);
    void (*gib_bytes)(DhRuf *, const uint8_t *, size_t);
    int32_t (*rufen)(DhRuf *, size_t stelle, const DhArg *args, size_t n, DhArg *aus);
    int32_t (*bild_groesse)(DhRuf *, size_t stelle, int32_t *breite, int32_t *hoehe);
    int32_t (*bild_lesen)(DhRuf *, size_t stelle, uint8_t *ziel, size_t laenge);
    int32_t (*bild_schreiben)(DhRuf *, size_t stelle, const uint8_t *quelle, size_t laenge);
    int32_t (*gib_bild)(DhRuf *, int32_t breite, int32_t hoehe, const uint8_t *rgba, size_t laenge);
    /* ab Schnittstelle 3 (abi >= 3): gehaltene Funktionen, Handle-Nummern */
    uint64_t (*funktion_halten)(DhRuf *, size_t stelle);              /* 0 = Fehler */
    int32_t (*rufen_gehalten)(DhRuf *, uint64_t id, const DhArg *args, size_t n, DhArg *aus);
    int32_t (*funktion_loslassen)(uint64_t id);                        /* aus jedem Faden */
    int64_t (*handle_anlegen)(DhRuf *, uint32_t art, void *zeiger);    /* Nummer, -1 = Fehler */
    int32_t (*gib_handle_nr)(DhRuf *, uint32_t art, int64_t nr);
    int64_t (*handle_suchen)(DhRuf *, uint32_t art, const void *zeiger); /* -1 = keins */
    /* ab 4: jeder DhArg der Laufzeit traegt in _frei einen Verweis auf seinen
       Wert (gueltig fuer den Aufruf); so zurueckgegeben meint er diesen Wert. */
    int32_t (*befehl_rufen)(DhRuf *, const uint8_t *name, size_t nlen, const DhArg *args, size_t n, DhArg *aus);
    int32_t (*gib_wert)(DhRuf *, const DhArg *wert);
    int32_t (*wert_feld)(DhRuf *, const DhArg *werte, size_t n, DhArg *aus);
    int32_t (*wert_map)(DhRuf *, const DhArg *schluessel, const DhArg *werte, size_t n, DhArg *aus);
    int32_t (*wert_tupel)(DhRuf *, const DhArg *werte, size_t n, DhArg *aus);
    int32_t (*wert_element)(DhRuf *, const DhArg *quelle, size_t i, DhArg *aus);
    int32_t (*wert_schluessel)(DhRuf *, const DhArg *quelle, size_t i, DhArg *aus);
    uint64_t (*wert_halten)(DhRuf *, const DhArg *wert); /* loslassen: funktion_loslassen */
    int32_t (*wert_holen)(DhRuf *, uint64_t id, DhArg *aus);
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

/* ab Schnittstelle 2, freiwillig: Hilfe und englische Meldungen */
typedef struct DhDoku { const char *name; const char *de; const char *en; } DhDoku;
typedef struct DhMeldung { const char *de; const char *en; } DhMeldung;
typedef struct DhDokuTafel {
    const DhDoku *befehle;
    size_t n_befehle;
    const DhMeldung *meldungen;
    size_t n_meldungen;
} DhDokuTafel;
const DhDokuTafel *dh_modul_doku(void);

/* ab Schnittstelle 3, freiwillig: Befehle, die gehaltene Funktionen rufen,
   ohne einen Parameter AS FUNCREF zu haben (sie laufen nie als
   Maschinencode; wer ruft und hier fehlt, bekommt einen Fehler) */
typedef struct DhNamen { const char *const *namen; size_t n; } DhNamen;
const DhNamen *dh_modul_ruft_code(void);

#endif
