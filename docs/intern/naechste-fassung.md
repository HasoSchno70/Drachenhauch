# Für die Notizen der nächsten Fassung

Sammelstelle, bis die Fassung ihre Notizen bekommt
(`docs/releases/release-<fassung>.md` und `.en.md`). Was hier steht, gehört
in den ersten Abschnitt „Was sich für bestehende Programme ändert“.

* **HTTP: Meldungen bei Netzfehlern.** Die `HTTP_*`-Befehle laufen jetzt
  über ureq 3 statt ureq 2. Was ureq zu einem Fehler sagt (englisch, nach
  der URL), hat darum einen anderen Wortlaut; unverändert bleiben der Befehl
  vorn, die URL und die Hinweise „keine Verbindung: …“ und „keine Antwort in
  der Zeitgrenze (HTTP_TIMEOUT)“. Eine URL ohne `http://` oder `https://`
  meldet jetzt `ungueltige URL '…' -- erwartet eine Adresse mit http:// oder
  https://` statt `Bad URL: failed to parse URL: …`. Wer den Text einer
  solchen Meldung vergleicht, prüft besser mit `INSTR` auf den Hinweis.

Was bis 2026.60 hier stand, ist in die Notizen der jeweiligen Fassung
(`docs/releases/`) eingegangen; die volle Liste steht in der Geschichte dieser Datei (git).
