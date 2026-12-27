// Was dhrt vom Browser braucht und emscripten nicht mitbringt.
// rust/build_wasm.py gibt die Datei dem Linker (--js-library), gerufen wird sie
// aus rust/drachenhauch_runtime/src/graphics.rs.
addToLibrary({
  // Bis zum naechsten Bild des Bildschirms warten; ms = Mindestabstand zweier
  // Bilder (SETFPS), 0 = jedes. setTimeout taugt dafuer nicht: der Browser
  // stellt es auf bis zu 16 ms genau, und zwei davon je Bild waren 32 Bilder in
  // der Sekunde, wo eine Millisekunde zu rechnen war (Demo Tiefenlicht, 2026-12).
  //
  // Der Zeitgeber daneben gewinnt nur, wenn der Browser gerade nicht zeichnet
  // (Tab im Hintergrund): dann laeuft das Programm wie bisher langsam weiter.
  $dhrtTakt: { faellig: 0 },
  dhrt_bild_abwarten__deps: ['$dhrtTakt'],
  dhrt_bild_abwarten__async: 'auto',
  dhrt_bild_abwarten: (ms) => new Promise((weiter) => {
    var fertig = false, frist = 0;
    var ende = () => { if (!fertig) { fertig = true; clearTimeout(frist); weiter(); } };
    var bild = (jetzt) => {
      if (fertig) return;
      if (jetzt < dhrtTakt.faellig) { requestAnimationFrame(bild); return; }
      // im Takt bleiben (144 Hz: im Mittel 60), aber Versaeumtes nicht nachholen
      dhrtTakt.faellig = Math.max(jetzt, dhrtTakt.faellig + ms);
      ende();
    };
    requestAnimationFrame(bild);
    frist = setTimeout(ende, Math.max(250, 2 * ms));
  }),
});
