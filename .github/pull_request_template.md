## Worum es geht / What this is about

<!-- Was aendert sich, und warum? Der Titel sagt das WAS -- hier steht das WARUM.
     Bei einem Fund: was war kaputt, und woran hat man es gemerkt?
     What changes, and why? The title says WHAT -- this says WHY. For a bug:
     what was broken, and how did it show? English is fine. -->

## Wie geprueft / How it was checked

<!-- Nicht "Tests laufen", sondern was tatsaechlich gemessen wurde. Faustregel
     aus diesem Repo: gegen den AERMSTEN Bau pruefen, nicht gegen die eigene
     Maschine -- die hat Grafik, Hardware-Features und einen nachsichtigen
     Linker. Wo ein Fund behauptet wird, gehoert die Gegenprobe dazu: schlaegt
     der neue Test gegen den alten Stand wirklich fehl?
     Not "tests pass" but what was actually measured. Where a fix is claimed,
     add the counter-check: does the new case really fail without the change?
     See docs/en/architektur.md, "Checking". -->

- [ ] die Pruefsammlungen wie in der CI / the test collections as in CI:
      `dhrt test tests/pruef`
      (mit / with `DHRT_NO_AUDIO=1`, wenn der Rechner keine Soundkarte hat /
      without a sound card)
- [ ] `rust/build_runtime.py` (bei Aenderungen an / for changes to `rust/`)
- [ ] Doku-Pruefer, wenn `docs/`, `CLAUDE.md` oder ein Buch betroffen ist /
      doc checkers when `docs/`, `CLAUDE.md` or a book is touched:
      `dhrt pruef`, `dhrt doku prosa --pruefen`, `tools/pruef_meldungen.js`

## Grenzen / Limits

<!-- Was ist NICHT abgedeckt? Was konnte hier nicht geprueft werden (macOS,
     Linux, Hardware, Netz)? Lieber hier benennen als in der CI entdecken.
     What is NOT covered? What could not be checked here (macOS, Linux,
     hardware, network)? Better named here than found in CI. -->
