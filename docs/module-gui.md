# Modul `gui`

Retained-Mode-GUI: Fenster und Widgets sind **persistente Objekte**. Einmal
angelegt, leben sie weiter — du baust die Oberfläche einmal auf und rufst pro
Frame nur noch `GUI_UPDATE()` (Maus/Tasten verarbeiten) und `GUI_DRAW()`
(zeichnen). Events fragst du per **Polling** ab (`IF GUI_CLICKED(btn) THEN ...`).

```basic
IMPORT "gui"
```

> Unterschied zum [`ui`-Modul](module-ui.md): `ui` ist **Immediate-Mode** —
> jedes Widget wird jeden Frame neu aufgerufen, kein Objekt bleibt bestehen.
> `gui` ist **Retained-Mode** mit echten Fenster-/Widget-Objekten, inklusive
> Verschieben (Drag an der Titelleiste), Z-Order (Klick bringt ein Fenster
> nach vorne), Fokus und Schließen-Button. Beide Module dürfen parallel
> benutzt werden. Widgets werden auf den **Fenster-Innenbereich geclippt** —
> wird ein Fenster kleiner gezogen, ragt nichts über Rand/Titelleiste hinaus.

## Übersicht

| Funktion | Rückgabe | Zweck |
|---|---|---|
| `GUI_WINDOW(title$, x, y, w, h)` | GUI_WINDOW | Fenster anlegen |
| `GUI_WINDOW_SET_MOVABLE(win, flag)` | — | per Titelleiste verschiebbar (Default: an) — bisher `GUI_WINDOW_MOVABLE` |
| `GUI_WINDOW_SET_TITLE(win, title$)` | — | Titelleiste nachträglich beschriften (Name des Dokuments, „Befehle" / „Datei öffnen") — bisher `GUI_WINDOW_TITLE` |
| `GUI_WINDOW_GLOW(win [, color [, duration_ms]])` | — | ein Lichtstreif zieht über das Fenster (Vorgabe warm, 1200 ms, von links nach rechts) -- siehe [Lichtstreif](#lichtstreif) |
| `GUI_WINDOW_GLOW_SET(win, key$, value)` | — | Lichtstreif einstellen: `farbe`, `dauer`, `pause` (ms bis zur Wiederkehr, 0 = einmal), `richtung` (rechts/links/unten/oben), `breite`, `staerke` (0..1), `rand`, `art` (`streif`, `lampe` oder `rahmen`) |
| `GUI_WINDOW_GLOW_STOP(win)` | — | den Lichtstreif anhalten |
| `GUI_WINDOW_GLOWING(win)` | BOOLEAN | läuft ein Lichtstreif (auch in der Pause zwischen zwei)? |
| `GUI_POPOVER(anchor, b, h [, side$])` | GUI_WINDOW | ein Kasten ohne Rahmen mit Pfeil, an ein Widget gehängt (`unten`, `oben`, `rechts`, `links`); beginnt verborgen -- siehe [Popover, Toast und Infoleiste](#popover-toast-und-infoleiste) |
| `GUI_POPOVER_SHOW(pop)` | — | den Popover zeigen, an sein Widget legen (am Bildschirmrand weicht er aus) und nach vorn holen |
| `GUI_POPOVER_HIDE(pop)` | — | den Popover verbergen |
| `GUI_POPOVER_CLOSED(pop)` | BOOLEAN | hat ihn der Nutzer in diesem Bild geschlossen (Klick daneben oder ESC)? |
| `GUI_TOAST(win, text$ [, kind$ [, ms]])` | — | eine Meldung unten im Fenster, die nach `ms` (Vorgabe 3000, 0 = bis zum Klick) ausblendet; Art `info`, `erfolg`, `warnung`, `fehler` |
| `GUI_TOAST_COUNT(win)` | INTEGER | wie viele Meldungen stehen da (höchstens vier)? |
| `GUI_TOAST_CLEAR(win)` | — | alle Meldungen ausblenden |
| `GUI_INFOBAR(win, text$ [, kind$ [, buttons$]])` | — | eine Leiste oben im Inhalt mit Text, bis zu vier Knöpfen (`"Neu laden\|Behalten"`) und einem Kreuz |
| `GUI_INFOBAR_ANSWER(win)` | INTEGER | in diesem Bild geklickt: Knopfnummer ab 1, -1 = das Kreuz, 0 = nichts |
| `GUI_INFOBAR_SHOWN(win)` | BOOLEAN | steht die Infoleiste da? |
| `GUI_INFOBAR_HIDE(win)` | — | die Infoleiste ausblenden |
| `GUI_INFOBAR_BUTTON_RECT(win, k)` | TUPLE | wo Knopf `k` steht (ab 1; -1 = das Kreuz wie bei `GUI_INFOBAR_ANSWER`) -- (x, y, b, h), nach dem ersten GUI_UPDATE |
| `GUI_DOCK(win, x, y, w, h)` | — | ein Dock auf dem Fenster einrichten bzw. sein Rechteck setzen -- Leisten links, rechts und unten, die Mitte bleibt dem Programm (siehe [Dock](#dock-andockbare-leisten)) |
| `GUI_DOCK_SET(win, key$, n)` | — | Maße des Docks: `kopf` (Höhe der Reiterzeile, 22), `rand` (8), `abstand` (zwischen Gruppen, 8), `fuge` (über dem unteren Bereich, 2) |
| `GUI_DOCK_PANEL(win, name$, title$, area$)` | — | eine Leiste als neue Gruppe am Ende von `links`, `rechts`, `unten` oder `schwebend` |
| `GUI_DOCK_TAB(win, name$, title$, beside$)` | — | eine Leiste als Reiter in die Gruppe einer anderen |
| `GUI_DOCK_ADD(win, name$, widget)` | — | ein Widget gehört zur Leiste: zu sehen nur, wenn sie es ist, obenauf, wenn sie schwebt |
| `GUI_DOCK_WINDOW(win, name$, window)` | — | ein ganzes Fenster (etwa aus `GUI_FROM_JSON`) als Inhalt der Leiste -- randlos, über dem Gastfenster |
| `GUI_DOCK_RECT(win, name$)` | TUPLE | das Inhaltsrechteck der Leiste (x, y, b, h); (0, 0, 0, 0), wenn sie nicht zu sehen ist |
| `GUI_DOCK_TAB_RECT(win, name$)` | TUPLE | wo der Reiter der Leiste steht (x, y, b, h) |
| `GUI_DOCK_HEAD_RECT(win, name$)` | TUPLE | der freie Teil des Kopfs rechts neben den Reitern -- Platz für Filter, Zähler, Knöpfe der Leiste |
| `GUI_DOCK_CENTER(win)` | TUPLE | das Rechteck der Mitte (x, y, b, h) |
| `GUI_DOCK_SHOWN(win, name$)` | BOOLEAN | ist der Inhalt der Leiste zu sehen (vorderer Reiter, Bereich an, nicht ausgeblendet)? |
| `GUI_DOCK_WHERE$(win, name$)` | STRING | `left`, `right`, `bottom`, `floating`, `window` (abgerissen, ein eigenes Fenster des Systems) oder `closed` -- englisch wie jedes Wort, das ein Getter liefert (bis 2026.54 deutsch); `GUI_DOCK_MOVE` nimmt beide Sprachen |
| `GUI_DOCK_SHOW(win, name$, on)` | — | eine Leiste ausblenden bzw. wieder zeigen (dann vorn) |
| `GUI_DOCK_ACTIVATE(win, name$)` | — | den Reiter der Leiste nach vorn holen |
| `GUI_DOCK_SET_TITLE(win, name$, title$)` | — | den Reiter neu beschriften — bisher `GUI_DOCK_TITLE` |
| `GUI_DOCK_GET_TITLE$(win, name$)` | STRING | die Beschriftung des Reiters — bisher `GUI_DOCK_TITLE$` |
| `GUI_DOCK_CLOSABLE(win, name$, on)` | — | ein Kreuz am Reiter: ein Klick blendet die Leiste aus und meldet sie |
| `GUI_DOCK_CLOSED$(win)` | STRING | die Leiste, deren Kreuz in diesem Bild geklickt wurde ("" = keine) |
| `GUI_DOCK_CHANGED(win)` | BOOLEAN | hat sich in diesem Bild ein Rechteck geändert (gezogen, umgeschaltet, abgetrennt)? Dann die Inhalte neu verteilen |
| `GUI_DOCK_AREA(win, area$, on)` | — | einen Bereich ein- oder ausblenden |
| `GUI_DOCK_AREA_SHOWN(win, area$)` | BOOLEAN | zeigt der Bereich etwas? |
| `GUI_DOCK_SET_SIZE(win, area$, px)` | — | Breite (links/rechts) bzw. Höhe (unten) eines Bereichs — bisher `GUI_DOCK_SIZE` |
| `GUI_DOCK_SHARE(win, name$, fraction)` | — | der Anteil der Gruppe der Leiste an ihrem Bereich, verglichen mit den anderen Gruppen dort |
| `GUI_DOCK_GET_SIZE(win, area$)` | INTEGER | Breite bzw. Höhe eines Bereichs |
| `GUI_DOCK_FLOAT(win, name$, x, y, w, h)` | — | eine Leiste abtrennen (schwebend an dieser Stelle) |
| `GUI_DOCK_MOVE(win, name$, area$ [, beside$])` | — | eine Leiste andocken: als neue Gruppe im Bereich oder als Reiter beside `beside$`; `fenster` reißt sie als eigenes Fenster ab (wo es keine echten Fenster gibt, bleibt sie schwebend) |
| `GUI_DOCK_STATE$(win)` | STRING | die Anordnung als JSON (Bereiche, Gruppen, Reiter vorn, Größen, schwebende, ausgeblendete) |
| `GUI_DOCK_SET_STATE(win, state$)` | — | eine Anordnung übernehmen; Leisten, die es noch nicht gibt, bekommen ihren Platz, sobald sie angemeldet werden |
| `GUI_WINDOW_SET_CLOSABLE(win, flag)` | — | Schließen-Button anzeigen (Default: aus) — bisher `GUI_WINDOW_CLOSABLE` |
| `GUI_WINDOW_NATIVE(win, on)` | BOOLEAN | das Fenster als **echtes OS-Fenster** (eigene Titelleiste, Taskleiste, zweiter Monitor) bzw. zurück ins Hauptfenster; `FALSE` heißt bei `on`: Rückfall, es bleibt ein gui-Fenster |
| `GUI_WINDOW_IS_NATIVE(win)` | BOOLEAN | ist es gerade ein echtes OS-Fenster? |
| `GUI_WINDOW_NATIVE_SCALE(win)` | FLOAT | um wie viel das native Fenster auf seinem Schirm größer gezeichnet wird als im Hauptfenster (Pixeldichte seines Schirms durch die des Hauptfensters); 1.0 im Hauptfenster |
| `GUI_POPUP_WINDOWS()` | INTEGER | wie viele Popups gerade als eigenes Fenster über den Rand ihres nativen Fensters stehen (0 = alle in ihrem Fenster) |
| `GUI_WINDOW_SET_VISIBLE(win, flag)` | — | Sichtbarkeit setzen — bisher `GUI_WINDOW_VISIBLE` |
| `GUI_WINDOW_FRONT(win)` | — | Fenster nach vorn holen, ohne ihm den Fokus zu geben -- fuer eine Vorschlagsliste oder einen Tooltip, der beim Tippen ueber dem Text liegen soll. Per `GUI_WINDOW_VISIBLE` eingeblendet liegt ein Fenster sonst hinter dem zuletzt angeklickten |
| `GUI_WINDOW_BACKGROUND(win, on)` | — | Hintergrundfenster: es bleibt hinter allen anderen Fenstern, auch wenn man hineinklickt oder `GUI_WINDOW_FRONT` ruft (den Fokus bekommt es trotzdem). Für ein randloses Hauptfenster, über dem Unterfenster liegen -- ohne das holte der erste Klick ins Hauptfenster es nach vorn, und es verdeckte die Unterfenster samt ihren Klicks |
| `GUI_WINDOW_IS_BACKGROUND(win)` | BOOLEAN | ist es ein Hintergrundfenster? |
| `GUI_WINDOW_SHOWN(win)` | BOOLEAN | ist das Fenster gerade sichtbar? Das Gegenstueck zum Setzer -- ohne den Getter muesste ein Programm sich merken, was es selbst gesetzt hat, und laege daneben, sobald der Nutzer das Fenster ueber sein Kreuz schliesst |
| `GUI_WINDOW_SET_RESIZABLE(win, flag)` | — | am unteren-rechten Griff größenveränderbar (Default: aus) — bisher `GUI_WINDOW_RESIZABLE` |
| `GUI_WINDOW_SCROLLABLE(win, flag)` | — | Inhalt scrollt, wenn er höher als das Fenster ist (Mausrad + Scrollbalken). Inhaltshöhe automatisch aus den Widgets. Default: aus |
| `GUI_WINDOW_CHROME(win, flag)` | — | Titelleiste/Rahmen/Buttons zeichnen? Aus = randlos, Inhalt ab oben (damit eine Form das OS-Fenster ausfüllen kann). Default: an |
| `GUI_WINDOW_DESIGN(win, flag)` | — | Entwurfsmodus: das Fenster wird gezeichnet, aber seine Widgets bekommen keine Eingabe (kein Hover, Klick, Fokus, Rückruf; auch kein Ziehen am Rahmen). Ein Form-Designer legt so echte Widgets auf die Fläche und verwaltet die Maus selbst — `GUI_HIT_TEST` und alle Setter gehen weiter. Default: aus |
| `GUI_WINDOW_SET_ZOOM(win, factor)` | — | ein Fenster im Entwurfsmodus vergrößert zeichnen (0.25 bis 4): die Lage bleibt, die Fläche wächst. Geometrie nach außen bleibt unvergrößert, `GUI_HIT_TEST` und `GUI_WINDOW_AT` rechnen die Maus zurück. Gezeichnet wird über eine Zwischenfläche, die weich vergrößert wird — Schrift ist bei 150–200 % etwas weich. Außerhalb des Entwurfsmodus ein Fehler (das Fenster nähme Eingaben an, und die Maus träfe daneben) — bisher `GUI_WINDOW_ZOOM` |
| `GUI_WINDOW_GET_ZOOM(win)` | FLOAT | der Faktor von `GUI_WINDOW_ZOOM` |
| `GUI_WINDOW_CLIP(win, x, y, b, h)` | — | ein Fenster im Entwurfsmodus nur in diesem Teil des Schirms zeigen (logische Punkte wie `GUI_WINDOW_SET_BOUNDS`): was draußen liegt, wird nicht gezeichnet und trifft keinen Klick (`GUI_HIT_TEST`, `GUI_WINDOW_AT`). `b` oder `h` ≤ 0 hebt den Zuschnitt auf. Außerhalb des Entwurfsmodus ein Fehler |
| `GUI_WINDOW_SET_MIN_SIZE(win, w, h)` | — | Mindestgröße beim Resizen (0 = keine) |
| `GUI_WINDOW_SET_MAX_SIZE(win, w, h)` | — | Maximalgröße beim Resizen (0 = keine) |
| `GUI_SEPARATOR(win, x, y, w)` | GUI_WIDGET | dekorative Trennlinie (horizontal) |
| `GUI_GROUPBOX(win, x, y, w, h, title$)` | GUI_WIDGET | gerahmte Gruppe mit eingelassenem Titel |
| `GUI_BIND(widget, key$[, form$])` | — | **Datenbindung**: das Widget trägt einen Schlüssel (Spaltennamen) — siehe [Datenbindung](#datenbindung) |
| `GUI_FORM_GET(win[, form$])` / `GUI_FORM_SET(win, values[, form$])` | MAP OF STRING / — | alle gebundenen Werte lesen / aus einer MAP setzen |
| `GUI_FORM_CLEAR` / `GUI_FORM_CLEAN` / `GUI_FORM_CHANGED(win[, form$])` | — / — / BOOL | leeren / als gespeichert markieren / seit dem letzten Setzen geändert? |
| `GUI_FORM_LOAD(win, db, table$, id[, form$])` | BOOL | Zeile `WHERE id = ?` in die Widgets laden |
| `GUI_FORM_SAVE(win, db, table$, id[, form$[, overwrite]])` | INTEGER | INSERT (id < 0) oder UPDATE, liefert die id -- **0, wenn nichts gespeichert wurde** (Zeile gelöscht oder inzwischen geändert) |
| `GUI_FORM_VERSION(win, column$[, form$])` | — | Versionsspalte: SAVE speichert nur, wenn die Zeile noch den Stand vom Laden trägt (leer = aus) — siehe [Datenbindung](#datenbindung) |
| `GUI_FORM_CONFLICT$(win[, form$])` | STRING | warum das letzte SAVE nichts gespeichert hat: `geaendert`, `geloescht` oder leer |
| `GUI_TEXTAREA_SET(ta, "umbruch", 1)` | — | Textbereich bricht an Wortgrenzen um (Notizen, Briefe) |
| `GUI_TEXTAREA_GET(ta, key$)` | Zahl | liest jede Einstellung von `GUI_TEXTAREA_SET` zurück (Schalter als 1/0) |
| `GUI_SET_MIN_SIZE(widget, min_w, min_h)` | — | Mindestmaß: ein gewichtetes Kind im Behälter und ein verankertes Widget schrumpfen nicht darunter |
| `GUI_GET_MIN_W(widget)` / `GUI_GET_MIN_H(widget)` | INTEGER | das gesetzte Mindestmaß, 0 = keins |
| `GUI_LAYOUT_MIN_W(layout)` / `GUI_LAYOUT_MIN_H(layout)` | INTEGER | was ein Behälter mindestens braucht — der Wert für `WINDOW_MIN_SIZE` |
| `GUI_TEXT_WIDTH(widget, text)` | INTEGER | wie breit das Widget `text` zeichnet (seine Schrift, Größe, Stil; logisch) — für Spalten- und Knopfbreiten, statt an der Zeichenzahl zu schätzen |
| `GUI_RULE(field, kind$, ...)` | — | **Prüfregel** anhängen (dahinter je nach Art `a, b` oder `muster$`, zuletzt optional die Meldung): `pflicht`, `zahl`, `ganz`, `bereich a b`, `laenge min max`, `email`, `datum`, `muster regex$` — siehe [Formularprüfung](#formularprüfung) |
| `GUI_VALIDATE(win)` / `GUI_VALIDATE_WIDGET(field)` | INTEGER / STRING | alle Regeln des Fensters prüfen (Zahl der Fehler, erstes Feld bekommt den Fokus) / ein Feld (Meldung oder "") |
| `GUI_GET_ERROR$(field)` / `GUI_SET_ERROR(field, message$)` / `GUI_CLEAR_ERRORS(win)` | STRING / — / — | Meldung lesen, von außen setzen (z. B. aus der Datenbank), alle löschen — bisher `GUI_ERROR` |
| `GUI_ERROR_LABEL(field, label)` / `GUI_VALIDATE_LIVE(win, on)` / `GUI_RULES_CLEAR(field)` | — | Beschriftung zeigt die Meldung / beim Verlassen eines Feldes prüfen / Regeln entfernen |
| `GUI_VSLIDER(win, x, y, h, min, max, default)` | GUI_WIDGET | **senkrechter Schieber** — `h` ist die Länge, der Wert wächst nach oben |
| `GUI_PROGRESS_SET(progress, "unbestimmt", 1)` | — | laufendes Band statt Wert, für alles, dessen Dauer man nicht kennt |
| `GUI_PROGRESS_GET(progress, key$)` | Zahl | liest jede Einstellung von `GUI_PROGRESS_SET` zurück (Schalter als 1/0) |
| `GUI_IMAGE_MODE(image, mode$)` / `GUI_IMAGE_MODE_GET(image)` | — / STRING | `stretch`/`strecken` (Vorgabe), `fit`/`einpassen`, `fill`/`fuellen`, `center`/`mitte`, `tile`/`kacheln`; der Getter liefert englisch |
| `GUI_TREE_ICON(tree, node, image)` / `GUI_TREE_COLOR(tree, node, color)` | — | Sinnbild und Textfarbe je Baumknoten; statt eines Bildes auch der Name eines eingebauten Sinnbilds (`"ordner"`), `""` nimmt es weg |
| `GUI_PANEL_ADD(panel, widget)` / `GUI_PANEL_REMOVE` / `GUI_PANEL_SCROLL(panel, y)` / `GUI_PANEL_SCROLL_GET(panel)` | — | ein **Panel, das seine Kinder rollt** (Mausrad, Rollbalken) — siehe [Feinschliff](#feinschliff-schieber-fortschritt-bild-baum-panel-ziehen) |
| `GUI_DRAGGABLE(widget, on)` / `GUI_DROP_TARGET(widget, on)` | — | **Ziehen zwischen Widgets**: Quelle und Ablage |
| `GUI_DRAGGING()` / `GUI_DROPPED(widget)` / `GUI_DROP_TEXT()` / `GUI_DROP_SOURCE()` / `GUI_DRAG_INDEX()` / `GUI_DROP_INDEX()` | GUI_WIDGET / BOOL / STRING / GUI_WIDGET / INTEGER / INTEGER | laufender Zug, Ablage in diesem Bild, was gezogen wurde, woher, welche Zeile, auf welche Zeile |
| `GUI_CURSORS(on)` | — | Zeigerformen je nach Stelle im Widget (Vorgabe an): Textstrich über Text, Hand über allem Anklickbaren, Doppelpfeil an Trennern, Spaltenkanten und am Fenstergriff |
| `GUI_SET_CURSOR(widget, form$)` / `GUI_GET_CURSOR$(widget)` | — / STRING | eigene Zeigerform über einem Widget (etwa einer Zeichenfläche); `auto` oder `""` = die gui entscheidet; der Getter liefert englisch |
| `GUI_LAYOUT(win, kind$, x, y, w, h)` | GUI_WIDGET | unsichtbarer **Layout-Behälter**: `zeile`, `spalte`, `fluss` (umbrechend) oder `raster:N` — verteilt seine Kinder in jedem `GUI_UPDATE` (siehe [Layout](#layout-größe-nach-inhalt-und-behälter)) |
| `GUI_LAYOUT_ADD(layout, widget[, weight])` / `GUI_LAYOUT_SPACER(layout[, weight])` / `GUI_LAYOUT_REMOVE(layout, widget)` | — | Kind anhängen (Gewicht 0 = eigene Größe, ab 1 = Anteil am Restplatz), Leerraum, lösen |
| `GUI_LAYOUT_SET(layout, key$, value)` | — | `abstand`, `rand`, `ausrichtung` (0/1/2 quer), `dehnen` (quer, Vorgabe an), `rahmen` (sichtbar zum Entwickeln), `auswahl` (Fließlayout: ein Klick wählt ein Kind) |
| `GUI_LAYOUT_GET(layout, key$)` | Zahl | liest jede Einstellung von `GUI_LAYOUT_SET` zurück (Schalter als 1/0) |
| `GUI_LAYOUT_SELECTED(layout)` | GUI_WIDGET | im Fließlayout mit `auswahl` gewähltes Kind (-1 = keins); ein Klick wählt, `GUI_CLICKED(layout)` meldet es -- siehe [Bausteine](#bausteine-fließlayout-alt-buchstaben-marken) |
| `GUI_LAYOUT_SELECT(layout, widget)` | — | ein Kind wählen (-1 = keins) |
| `GUI_MNEMONICS(on)` | — | Alt-Buchstaben: `&` im Text von Knopf, Kästchen, Radio, Kippschalter und Beschriftung markiert ihn (`&&` = ein `&`) |
| `GUI_LABEL_SET(label, key$, value)` | — | `kuerzen` (`aus`, `ende`, `mitte`, `anfang` -- mit "..." auf die Breite, der Hilfetext zeigt den ganzen Text), `auswaehlbar` (mit der Maus markieren, Strg+C kopiert) |
| `GUI_LABEL_GET(label, key$)` | Zahl | liest jede Einstellung von `GUI_LABEL_SET` zurück (Schalter als 1/0) |
| `GUI_LABEL_SELECTION$(label)` | STRING | was in einer markierbaren Beschriftung markiert ist |
| `GUI_SLIDER_SET(sl, key$, value)` | — | `marken` (so viele gleichmäßig verteilte, 0 oder 2..101), `wert_zeigen`, `einrasten` (an den Marken), `stellen` (Nachkommastellen der Anzeige) |
| `GUI_SLIDER_GET(sl, key$)` | Zahl | liest jede Einstellung von `GUI_SLIDER_SET` zurück (Schalter als 1/0) |
| `GUI_SLIDER_MARK(sl, value [, text$])` | — | eine Marke an diesem Wert, beschriftet unter dem Regler |
| `GUI_SLIDER_CLEAR_MARKS(sl)` | — | alle Marken weg |
| `GUI_BUSY(win, x, y, d)` | GUI_WIDGET | ein Kreisel (drehende Punkte) für etwas ohne bekannte Dauer; mit `GUI_PROGRESS_SET(k, "unbestimmt", 0)` ein Ring, der den Wert zeigt |
| `GUI_DATE_MARK(dp, date$ [, color])` | — | einen Tag im Datumswähler markieren (ein Punkt unter der Zahl; Vorgabe Akzent) |
| `GUI_DATE_UNMARK(dp, date$)` | — | eine Marke wegnehmen |
| `GUI_DATE_CLEAR_MARKS(dp)` | — | alle Marken weg |
| `GUI_DATE_MARKED(dp, date$)` | BOOLEAN | ist der Tag markiert? |
| `GUI_SIZE_GROUP(widget, group$ [, kind$])` | — | alle Widgets einer Gruppe bekommen dasselbe Maß, das größte (`breite`, `hoehe`, `beide`; Gruppe "" = heraus) |
| `GUI_FONT_DIALOG(title$ [, size])` | GUI_WINDOW | modale Schriftwahl: Suchfeld, Liste der Systemschriften, Größe, Vorschau; Antwort über `GUI_ANSWER` |
| `GUI_FONT_DIALOG_PATH$(dlg)` | STRING | die gewählte Schrift -- für `LOADFONT` (auch nach der Antwort lesbar) |
| `GUI_FONT_DIALOG_SIZE(dlg)` | INTEGER | die gewählte Größe |
| `GUI_AUTOSIZE(widget)` | — | Breite und Höhe aus dem Inhalt; Breite oder Höhe `0` beim Anlegen heißt dasselbe |
| `GUI_SET_ANCHOR(widget, edges$)` | — | Anchoring: an welchen Kanten das Widget klebt (Teilmenge von `"lrtb"`, Default `"lt"` = oben-links). Beim Fenster-Resize fließen die Widgets mit: links+rechts → dehnen, nur rechts → mitwandern, keiner → zentrieren (analog oben/unten). |
| `GUI_GET_ANCHOR$(widget)` | STRING | die Kanten, an denen es klebt, in der Reihenfolge `"lrtb"` (Vorgabe `"lt"`) |
| `GUI_WINDOW_IS_CLOSED(win)` | BOOLEAN | wurde das Fenster geschlossen? — bisher `GUI_WINDOW_CLOSED` |
| `GUI_BUTTON(win, text$, x, y, w, h)` | GUI_WIDGET | Knopf |
| `GUI_BUTTON_VARIANT(button, kind$)` | — | Knopfart: `standard`, `primaer`, `erfolg`, `warnung`, `gefahr`, `umriss`, `flach`, `link` |
| `GUI_BUTTON_GET_VARIANT$(button)` | STRING | die Knopfart als Name, englisch (`primary`) |
| `GUI_ICON_BUTTON(win, x, y, w, h, tex[, text$])` | GUI_WIDGET | Knopf mit Icon (Textur-Handle oder Name eines eingebauten Sinnbilds); ohne Text = flacher Toolbar-Button |
| `GUI_SET_ICON(button, tex)` | — | Icon eines Buttons setzen/ersetzen (-1 entfernt) |
| `GUI_GET_ICON$(button)` / `GUI_GET_ICON(button)` | STRING / INTEGER | das eingebaute Sinnbild (`""` ohne) bzw. die Textur (-1 ohne) |
| `GUI_SET_ROUND(widget, round)` / `GUI_GET_ROUND(widget)` | — / BOOLEAN | Knopf rund statt eckig zeichnen (für Knöpfe mit nur einem Sinnbild) |
| `GUI_TOOLBAR(win, x, y, w, h)` | GUI_WIDGET | Werkzeugleiste: mit Einträgen (`GUI_TOOLBAR_ADD`) verteilt, zeichnet und meldet sie ihre Knöpfe selbst; ohne Einträge ein flacher Streifen |
| `GUI_TOOLBAR_ADD(tb, icon[, tip$[, text$]])` | INTEGER | Knopf anhängen — `icon` ist der Name eines eingebauten Sinnbilds oder ein Bild; liefert die Nummer des Eintrags |
| `GUI_TOOLBAR_SEPARATOR(tb)` | INTEGER | senkrechter Trenner als Eintrag |
| `GUI_TOOLBAR_SPACER(tb)` | INTEGER | Lücke, die den Rest der Leiste nach rechts schiebt |
| `GUI_TOOLBAR_CLICKED(tb)` | INTEGER | Nummer des Knopfes, der in diesem Bild geklickt wurde, sonst -1 |
| `GUI_TOOLBAR_COUNT(tb)` | INTEGER | Zahl der Einträge (Trenner und Lücken zählen mit) |
| `GUI_TOOLBAR_CLEAR(tb)` | — | alle Einträge entfernen |
| `GUI_TOOLBAR_ENABLE(tb, entry, on)` | — | Knopf sperren oder freigeben |
| `GUI_TOOLBAR_ENABLED(tb, entry)` | BOOLEAN | ob ein Knopf bedienbar ist |
| `GUI_TOOLBAR_CHECKABLE(tb, entry, on)` | — | Knopf kippbar machen: ein Klick schaltet ihn ein und aus |
| `GUI_TOOLBAR_SET_CHECKED(tb, entry, on)` | — | kippbaren Knopf ein- oder ausschalten |
| `GUI_TOOLBAR_CHECKED(tb, entry)` | BOOLEAN | ob ein kippbarer Knopf eingeschaltet ist |
| `GUI_TOOLBAR_SET_ICON(tb, entry, icon)` | — | Sinnbild eines Eintrags wechseln (Name oder Bild) |
| `GUI_TOOLBAR_SET_TIP(tb, entry, tip$)` | — | Tooltip eines Eintrags |
| `GUI_TOOLBAR_SET_TEXT(tb, entry, text$)` | — | Beschriftung eines Eintrags |
| `GUI_TOOLBAR_SET(tb, key$, value)` | — | `beschriftung` (0/1: Text neben dem Sinnbild), `symbolgroesse` (Punkte, 0 = aus der Höhe) |
| `GUI_TOOLBAR_GET(tb, key$)` | Zahl | liest `beschriftung` und `symbolgroesse` zurück (Schalter als 1/0) |
| `GUI_TOOLBAR_ITEM_X(tb, entry)` | INTEGER | linke Kante eines Eintrags im Fenster (wie `GUI_GET_X`); ein Eintrag im Überlauf (`GUI_TOOLBAR_OVERFLOW`) hat keine und ist ein Fehler |
| `GUI_TOOLBAR_ITEM_W(tb, entry)` | INTEGER | Breite eines Eintrags |
| `GUI_TOOLBAR_OVERFLOW(tb)` | INTEGER | wie viele Knöpfe gerade im »-Menü stehen (0 = alles passt) |
| `GUI_STATUSBAR(win, x, y, w, h[, text$])` | GUI_WIDGET | Statusleiste; `text$` ist das erste Feld |
| `GUI_STATUSBAR_ADD(sb, text$, width[, align$])` | INTEGER | Feld anhängen: `width` in Punkten, 0 = teilt sich den Rest; `links`/`mitte`/`rechts`. Passt ein Text nicht, endet er mit `...` |
| `GUI_STATUSBAR_SET_TEXT(sb, field, text$)` | — | Text eines Feldes (`GUI_SET_TEXT` meint Feld 0) — bisher `GUI_STATUSBAR_SET` |
| `GUI_STATUSBAR_TEXT$(sb, field)` | STRING | Text eines Feldes |
| `GUI_STATUSBAR_SET_TIP(sb, field, tip$)` | — | Tooltip eines Feldes — bisher `GUI_STATUSBAR_TIP` |
| `GUI_STATUSBAR_GET_TIP$(sb, field)` | STRING | Tooltip eines Feldes lesen — bisher `GUI_STATUSBAR_TIP$` |
| `GUI_STATUSBAR_CLICKABLE(sb, field, on)` | — | Feld anklickbar machen |
| `GUI_STATUSBAR_CLICKED(sb)` | INTEGER | Nummer des Feldes, das in diesem Bild geklickt wurde, sonst -1 |
| `GUI_STATUSBAR_COUNT(sb)` | INTEGER | Zahl der Felder |
| `GUI_STATUSBAR_FIELD_X(sb, field)` | INTEGER | linke Kante eines Feldes im Fenster |
| `GUI_STATUSBAR_FIELD_W(sb, field)` | INTEGER | Breite eines Feldes |
| `GUI_BREADCRUMB(win, x, y, w, h)` | GUI_WIDGET | Pfadleiste (Brotkrumen) |
| `GUI_BREADCRUMB_ADD(bc, text$[, value$])` | INTEGER | Teil anhängen, mit unsichtbarem Wert |
| `GUI_BREADCRUMB_SET_ITEMS(bc, parts)` | — | alle Teile auf einmal (ARRAY OF STRING); derselbe Pfad noch einmal ändert nichts — bisher `GUI_BREADCRUMB_SET` |
| `GUI_BREADCRUMB_CLEAR(bc)` | — | alle Teile entfernen |
| `GUI_BREADCRUMB_COUNT(bc)` | INTEGER | Zahl der Teile |
| `GUI_BREADCRUMB_CLICKED(bc)` | INTEGER | Nummer des Teils, der in diesem Bild geklickt wurde, sonst -1 |
| `GUI_BREADCRUMB_TEXT$(bc, part)` | STRING | Text eines Teils |
| `GUI_BREADCRUMB_DATA$(bc, part)` | STRING | unsichtbarer Wert eines Teils |
| `GUI_BREADCRUMB_FIRST_VISIBLE(bc)` | INTEGER | erster sichtbarer Teil; die davor stehen unter „…“ |
| `GUI_LABEL(win, text$, x, y[, color])` | GUI_WIDGET | Text |
| `GUI_SET_ALIGN(widget, align$)` | — | Text links, `mitte` oder `rechts` ausrichten (Beschriftung, Knopf, Textfeld) |
| `GUI_GET_ALIGN$(widget)` | STRING | die gesetzte Ausrichtung, englisch (`left`, `center`, `right`); `""` = die Vorgabe der Art |
| `GUI_SET_WRAP(label, width)` | — | Beschriftung bei `width` Pixeln an Wortgrenzen umbrechen (0 = aus); die Höhe folgt dem Text |
| `GUI_GET_WRAP(label)` | INTEGER | die Umbruchbreite, 0 = aus |
| `GUI_WINDOW_DEFAULT(win, button)` | — | Standard-Knopf: Enter im Fenster löst ihn aus (-1 = keiner) |
| `GUI_WINDOW_CANCEL(win, button)` | — | Abbrechen-Knopf: ESC löst ihn aus (-1 = keiner) |
| `GUI_CHECKBOX(win, label$, x, y[, default])` | GUI_WIDGET | Toggle |
| `GUI_SLIDER(win, x, y, w, min, max[, default])` | GUI_WIDGET | Wert-Schieber |
| `GUI_KNOB(win, x, y, size, min, max, value = 0)` | GUI_WIDGET | Drehknopf (Wert über `GUI_VALUE`) |
| `GUI_TOGGLE(win, text, x, y, on = FALSE)` | GUI_WIDGET | Kippschalter (Zustand über `GUI_CHECKED`) |
| `GUI_PROGRESS(win, x, y, w, h)` | GUI_WIDGET | Fortschrittsbalken (Wert über `GUI_SET_VALUE`) |
| `GUI_SKIN(kind, image, border = 0)` | — | eine Bildhaut (Neun-Teile-Bild) für alle Widgets einer Art; `image` -1 nimmt sie weg |
| `GUI_SPINNER(win, x, y, w, min, max[, default[, step]])` | GUI_WIDGET | Zahlenfeld mit +/- (Klick/Mausrad/Pfeiltasten; Wert via `GUI_VALUE`). Mit dem Fokus nimmt es auch getippte Zahlen (Komma wie Punkt): das erste Getippte ersetzt den markierten Wert, eine Zahl im Bereich gilt schon beim Tippen, Enter oder Fokus woanders klemmt auf min/max (meldet `GUI_ENTERED`), ESC holt den Wert von vorher zurück; ganzzahlig bleibt ganz |
| `GUI_SPLITTER(win, x, y, length, orient$, min, max)` | GUI_WIDGET | verschiebbare Trennlinie (`"v"`/`"h"`); Position via `GUI_VALUE` |
| `GUI_PANEL(win, x, y, w, h[, title$])` | GUI_WIDGET | Container (Deko) |
| `GUI_TEXTINPUT(win, x, y, w, h[, placeholder$])` | GUI_WIDGET | einzeiliges Eingabefeld (Caret + Selektion, Strg+Z/Y); der Platzhalter steht gedaempft da, bis getippt wird -- auch mit Fokus |
| `GUI_TEXTINPUT_SET(tf, key$, value)` | — | `passwort`, `nur_lesen`, `maxlaenge`, `zahlen` (0 frei, 1 ganze Zahl, 2 Kommazahl, 3 Geldbetrag in Cent), `suche` (Suchfeld mit Lupe und Kreuz) |
| `GUI_TEXTINPUT_GET(tf, key$)` | INTEGER | liest dieselben Schlüssel zurück (Schalter als 0/1) |
| `GUI_TEXTINPUT_PLACEHOLDER$(tf)` | STRING | der graue Text im leeren Feld (auch eines `GUI_TEXTAREA`) |
| `GUI_TEXTINPUT_PLACEHOLDER(tf, text$)` | — | den grauen Text im leeren Feld später ändern |
| `GUI_TEXTAREA_PLACEHOLDER(ta, text$)` / `GUI_TEXTAREA_PLACEHOLDER$(ta)` | — / STRING | der graue Text im leeren Textbereich |
| `GUI_UNDO(tf)` / `GUI_REDO(tf)` | BOOLEAN | einen Schritt zurück bzw. wieder vor, wie Strg+Z / Strg+Y (Textfeld und Textbereich); `TRUE`, wenn es einen gab |
| `GUI_CAN_UNDO(tf)` / `GUI_CAN_REDO(tf)` | BOOLEAN | gibt es einen Schritt? -- etwa für einen Menüeintrag, der sonst ausgegraut ist |
| `GUI_UNDO_CLEAR(tf)` | — | den Verlauf vergessen (nach dem Laden einer Datei) |
| `GUI_TEXTINPUT_ICON(tf, left$, right$)` | — | ein eingebautes Sinnbild left und right im Feld ("" = keins) -- siehe [Suchfeld, Sinnbilder, Vorschläge](#suchfeld-sinnbilder-vorschläge) |
| `GUI_ICON_CLICKED(tf)` | INTEGER | in diesem Bild angeklicktes Sinnbild: 1 links, 2 rechts, 0 keins |
| `GUI_SEARCH_CHANGED(tf)` | BOOLEAN | ein Suchfeld meldet seinen Text: 150 ms nach dem letzten Anschlag, sofort bei Enter, Kreuz und ESC |
| `GUI_TEXTINPUT_COMPLETION(tf, entries)` | — | Vorschläge beim Tippen: was mit dem Getippten anfängt zuerst, dann was es enthält ([] = keine) |
| `GUI_COMPLETION_CHOSEN(tf)` | INTEGER | in diesem Bild übernommener Vorschlag (Index in `eintraege`, -1 = keiner) |
| `GUI_COMPLETION_OPEN(tf)` | BOOLEAN | steht die Vorschlagsliste offen? |
| `GUI_ENTERED(tf)` | BOOLEAN | wurde in diesem Bild Enter im Textfeld gedrückt? |
| `GUI_ON_ENTER(tf, handler)` | — | Rückruf dafür |
| `GUI_TEXTAREA(win, x, y, w, h[, placeholder$])` | GUI_WIDGET | **mehrzeiliges** Textfeld (ENTER = neue Zeile, scrollt senkrecht und waagerecht, Pfeile, Selektion via Maus-Drag/Shift+Pfeil, Strg+A/C/X/V). Als **Code-Feld** einfärbbar — siehe [Code-Feld](#das-textarea-als-code-feld) |
| `GUI_TABLE(win, x, y, w, h[, headers, cells])` | GUI_WIDGET | scrollbare Tabelle (Header + Body) |
| `GUI_TREE(win, x, y, w, h)` | GUI_WIDGET | Baum-Ansicht (auf-/zuklappbar, scrollbar) |
| `GUI_TREE_ADD(tree, parent, label$)` | INT | Knoten anhängen (parent = -1 = Wurzel), liefert Knoten-id |
| `GUI_TREE_CLEAR(tree)` | — | alle Knoten löschen |
| `GUI_TREE_SELECTED(tree)` / `GUI_TREE_SET_SELECTED(tree, node)` | INT / — | gewählten Knoten lesen/setzen (-1 = keiner) |
| `GUI_TREE_LABEL(tree, node)` | STRING | Text eines Knotens |
| `GUI_TREE_COUNT(tree)` | INTEGER | wie viele Knoten der Baum hat (auch zugeklappte) |
| `GUI_TREE_SET_LABEL(tree, node, label)` | — | einen Knoten umbenennen |
| `GUI_TREE_REMOVE(tree, node)` | — | einen Knoten samt Kindern entfernen; die Nummern dahinter rücken auf |
| `GUI_TABCONTROL_ITEM_RECT(tc, page)` | TUPLE | (x, y, b, h) des Kopfs einer Seite, logisch auf dem Schirm wie `GUI_WINDOW_GET_X` (dorthin legt man Fenster und Popups; die Lage im Fenster ist das minus `GUI_WINDOW_GET_X`/`_Y` und die Titelleiste) (bis 2026.53 in Bildschirmpunkten) |
| `GUI_TABCONTROL_ITEM_SCREEN_RECT(tc, page)` | TUPLE | (x, y, b, h) des Kopfs einer Seite auf dem Bildschirm, aus derselben Rechnung wie Zeichnen und Klick -- für Prüfungen mit echten Klicks |
| `GUI_TREE_ITEM_RECT(tree, node)` | TUPLE | (x, y, b, h) eines Knotens, logisch auf dem Schirm wie `GUI_WINDOW_GET_X` (dorthin legt man Fenster und Popups; die Lage im Fenster ist das minus `GUI_WINDOW_GET_X`/`_Y` und die Titelleiste); unter einem zugeklappten (0, 0, 0, 0) (bis 2026.53 in Bildschirmpunkten) |
| `GUI_TREE_ITEM_SCREEN_RECT(tree, node)` | TUPLE | (x, y, b, h) eines Knotens auf dem Bildschirm, x am Anfang der Beschriftung; unter einem zugeklappten (0, 0, 0, 0) -- für Prüfungen mit echten Klicks |
| `GUI_TREE_EXPAND(tree, node, flag)` | — | Knoten auf-/zuklappen |
| `GUI_TREE_EXPANDED(tree, node)` | BOOLEAN | ist der Knoten aufgeklappt? |
| `GUI_TREE_SET(tree, key$, value)` | — | Einstellung am Baum: `mehrfachauswahl`, `kaestchen`, `bearbeitbar` (F2 benennt um) |
| `GUI_TREE_GET(tree, key$)` | Zahl | liest jede Einstellung von `GUI_TREE_SET` zurück (Schalter als 1/0) |
| `GUI_TREE_EDIT(tree, node)` | — | Knoten umbenennen: Eingabefeld über dem Namen, alles markiert (nicht beim Dateibaum) |
| `GUI_TREE_EDITED(tree)` | INTEGER | in diesem Bild umbenannter Knoten, -1 = keiner |
| `GUI_TREE_EDITING(tree)` | INTEGER | Knoten, der gerade umbenannt wird, -1 = keiner |
| `GUI_TREE_PLACEHOLDER(tree, text$)` | — | Hinweis, wenn der Baum leer ist |
| `GUI_TREE_PLACEHOLDER$(tree)` | STRING | der gesetzte Hinweis (`""` = keiner) |
| `GUI_TREE_SEL_COUNT(tree)` | INTEGER | wie viele Knoten ausgewählt sind |
| `GUI_TREE_SEL_NODE(tree, i)` | INTEGER | die i-te ausgewählte Knoten-id (-1 = keine mehr) |
| `GUI_TREE_IS_SELECTED(tree, node)` | BOOLEAN | ist dieser Knoten ausgewählt? |
| `GUI_TREE_SELECT(tree, node, on)` | — | einen Knoten dazunehmen oder herausnehmen |
| `GUI_TREE_CLEAR_SELECTION(tree)` | — | Auswahl leeren |
| `GUI_TREE_CHECKED(tree, node)` | BOOLEAN | ist der Haken an diesem Knoten gesetzt (nur mit `kaestchen`)? |
| `GUI_TREE_SET_CHECKED(tree, node, on)` | — | Haken setzen oder wegnehmen |
| `GUI_FILETREE(win, x, y, w, h, root$ = ".")` | GUI_WIDGET | Dateibaum: holt seine Knoten selbst von der Platte, jeden Ordner erst beim Aufklappen |
| `GUI_FILETREE_SET(ft, key$, value)` | — | `ordner_zuerst`, `verborgene`, `nur_ordner`, `mehrfachauswahl`, `kaestchen`, `klick_klappt`, `nach_art` (Dateien eines Ordners nach der Reihenfolge der Muster von `GUI_FILETREE_ICON`, ersatzweise `GUI_FILETREE_COLOR`, erst darin nach dem Namen), `auffrischen` (Millisekunden, 0 = nie) |
| `GUI_FILETREE_GET(ft, key$)` | Zahl | liest jede Einstellung von `GUI_FILETREE_SET` zurück (Schalter als 1/0) |
| `GUI_FILETREE_FILTER(ft, pattern$)` | — | welche Dateien er zeigt (`*.dh;*.md`, leer = alle) |
| `GUI_FILETREE_SKIP(ft, names$)` | — | Namen oder Muster, die er überspringt — Ordner wie Dateien (`target;__pycache__;_*`) |
| `GUI_FILETREE_SET_ROOT(ft, path$)` / `GUI_FILETREE_ROOT$(ft)` | — / STRING | Wurzelordner setzen und lesen |
| `GUI_FILETREE_REFRESH(ft)` | — | jetzt neu von der Platte lesen |
| `GUI_FILETREE_SELECTED$(ft)` | STRING | voller Weg der Auswahl (leer = keine) |
| `GUI_FILETREE_SELECT(ft, path$)` | — | einen Weg auswählen; die Ordner darüber klappen dafür auf, und die Zeile wird ins Bild gerollt |
| `GUI_FILETREE_ACTIVATED$(ft)` | STRING | was in diesem Bild per Doppelklick oder Enter geöffnet wurde (leer = nichts) |
| `GUI_FILETREE_IS_DIR(ft, path$ = "")` | BOOLEAN | ist das ein Ordner? Ohne Weg gilt die Auswahl |
| `GUI_FILETREE_EXPAND(ft, path$, on)` | — | einen Ordner auf- oder zuklappen |
| `GUI_FILETREE_COUNT(ft)` / `GUI_FILETREE_PATH$(ft, i)` | INTEGER / STRING | die sichtbaren Zeilen zählen und lesen |
| `GUI_FILETREE_SEL_COUNT(ft)` / `GUI_FILETREE_SEL_PATH$(ft, i)` | INTEGER / STRING | die Mehrfachauswahl zählen und lesen |
| `GUI_FILETREE_CHECKED(ft, path$)` / `GUI_FILETREE_SET_CHECKED(ft, path$, on)` | BOOLEAN / — | Haken an einem Weg lesen und setzen |
| `GUI_FILETREE_CHECKED_COUNT(ft)` / `GUI_FILETREE_CHECKED_PATH$(ft, i)` | INTEGER / STRING | alle angehakten Wege, auch die gerade zugeklappten |
| `GUI_FILETREE_ICONS(ft, folder_icon, file_icon)` | — | Sinnbilder für Ordner und Dateien (-1 = keins) |
| `GUI_FILETREE_COLOR(tree, pattern$, color)` | — | Textfarbe je Dateiart: Muster wie beim Filter (`"*.json;*.ini"`), `"/"` für Ordner; das erste passende gilt, -1 nimmt die Farbe weg |
| `GUI_FILETREE_ICON(ft, pattern$, icon$)` | — | eingebautes Sinnbild je Dateiart, nach derselben Regel wie die Farbe, gezeichnet in der Farbe des Namens; ein Ordner mit `"ordner"` zeigt aufgeklappt `"ordner_offen"`, `""` nimmt es weg |
| `GUI_TABCONTROL(win, x, y, w, h)` | GUI_WIDGET | Reiter **innerhalb** eines Fensters (Karteikasten); passen die Köpfe nicht in die Breite, werden die breitesten zuerst schmaler und ihr Titel gekürzt |
| `GUI_TABCONTROL_ADD(tc, title$)` | INTEGER | eine Seite anhängen, liefert ihre Nummer |
| `GUI_TABCONTROL_ADD_WIDGET(tc, widget, page)` | — | ein Widget auf eine Seite legen; es behält seine Lage im Fenster |
| `GUI_TABCONTROL_PAGE(tc)` / `GUI_TABCONTROL_SET_PAGE(tc, page)` | INTEGER / — | vordere Seite lesen und setzen |
| `GUI_TABCONTROL_COUNT(tc)` | INTEGER | wie viele Seiten es gibt |
| `GUI_TABCONTROL_TITLE$(tc, i)` / `GUI_TABCONTROL_SET_TITLE(tc, i, title$)` | STRING / — | Beschriftung einer Seite lesen und setzen |
| `GUI_TABCONTROL_REMOVE(tc, i)` | — | eine Seite entfernen; ihre Kinder bleiben als Widgets bestehen |
| `GUI_TABCONTROL_SET(tc, "schliessbar", an)` | — | jeder Reiter bekommt ein Kreuz; geschlossen wird nichts, gemeldet wird über `GUI_TABCONTROL_CLOSED` |
| `GUI_TABCONTROL_GET(tc, key$)` | Zahl | liest jede Einstellung von `GUI_TABCONTROL_SET` zurück (Schalter als 1/0) |
| `GUI_TABCONTROL_CLOSED(tc)` | INTEGER | welche Seite in diesem Bild zu soll (Kreuz oder mittlere Maustaste), -1 = keine; das Programm entfernt sie selbst |
| `GUI_RICHTEXT(win, x, y, w, h, text$ = "")` | GUI_WIDGET | **gesetzter Text**: Markdown wird gesetzt statt nur angezeigt |
| `GUI_RICHTEXT_SET_TEXT(rt, text$)` | — | neuen Markdown-Quelltext setzen (`GUI_SET_TEXT` tut dasselbe) |
| `GUI_RICHTEXT_SET(rt, key$, value)` | — | `groesse` (Grundschrift), `codeschrift` (FONT-Handle für Codeblöcke) und die Farben der Codeblöcke `farbe_kommentar`/`farbe_text`/`farbe_zahl`/`farbe_schluessel`/`farbe_name`/`farbe_operator` (-1 = Vorgabe passend zum Grund) |
| `GUI_RICHTEXT_GET(rt, key$)` | Zahl | liest jede Einstellung von `GUI_RICHTEXT_SET` zurück (Schalter als 1/0) |
| `GUI_RICHTEXT_HEADINGS(rt)` | ARRAY OF STRING | die Überschriften (`#` bis `###`) ohne Auszeichnung, aus der Quelle -- stimmen gleich nach `SET_TEXT` |
| `GUI_RICHTEXT_HEADING_LEVELS(rt)` | ARRAY OF INTEGER | ihre Stufen 1..3, in derselben Reihenfolge |
| `GUI_RICHTEXT_CODE_BUTTONS(rt, buttons$)` | — | Knöpfe an jedem Codeblock, getrennt mit `\|` (z. B. `"Kopieren\|Starten"`); leer = keine. Der Block bekommt oben einen Streifen dafür |
| `GUI_RICHTEXT_CODE_ACTION$(rt)` | STRING | Beschriftung des Code-Knopfs, der in diesem Bild gedrückt wurde (leer = keiner); feuert auch `GUI_ON_CLICK` |
| `GUI_RICHTEXT_CODE$(rt)` | STRING | der Code des Blocks, an dem zuletzt ein Knopf gedrückt wurde (ohne die Zäune) |
| `GUI_RICHTEXT_GOTO_HEADING(rt, nr)` | — | zur Überschrift Nummer `nr` rollen; vor dem Satz wird der Sprung vorgemerkt |
| `GUI_RICHTEXT_HEADING_AT(rt)` | INTEGER | in welchem Abschnitt der obere Rand steht (-1 = davor) -- für ein Inhaltsverzeichnis, das mitgeht |
| `GUI_RICHTEXT_LINK$(rt)` | STRING | welcher Verweis in diesem Bild angeklickt wurde (leer = keiner) |
| `GUI_RICHTEXT_FIND(rt, text$, from = -1)` | INTEGER | zur ersten Fundstelle rollen; liefert deren y oder -1 (0 = vorgemerkt: direkt nach `SET_TEXT` wird erst gesucht, wenn der neue Text gesetzt ist) |
| `GUI_RICHTEXT_SCROLL(rt, y)` / `GUI_RICHTEXT_SCROLL_GET(rt)` | — / INTEGER | Blickversatz setzen und lesen, logisch (bis 2026.53 in Bildschirmpunkten) |
| `GUI_RICHTEXT_HEIGHT(rt)` | INTEGER | wie hoch der Satz geworden ist, logisch |
| `GUI_RICHTEXT_SELECTION$(rt)` | STRING | der markierte Text, Zeilen durch Umbruch getrennt (leer = keine Auswahl) |
| `GUI_RICHTEXT_SELECT_ALL(rt)` | — | alles markieren (wie Strg+A) |
| `GUI_RICHTEXT_CLEAR_SELECTION(rt)` | — | Auswahl aufheben |
| `GUI_RICHTEXT_FIND_NEXT(rt, text$)` | INTEGER | nächste Fundstelle ab der Auswahl markieren und ins Bild rollen, mit Umlauf; y der Zeile oder -1 |
| `GUI_RICHTEXT_FIND_PREV(rt, text$)` | INTEGER | vorige Fundstelle, mit Umlauf; y der Zeile oder -1 |
| `GUI_RICHTEXT_MARK_ALL(rt, text$)` | INTEGER | alle Fundstellen schwach hervorheben (leer = aus); liefert ihre Zahl |
| `GUI_TIMEPICKER(win, x, y, w = 0, h = 0)` | GUI_WIDGET | Uhrzeit: Felder mit Pfeilen für Stunde, Minute und (auf Wunsch) Sekunde |
| `GUI_GET_TIME$(tp)` | STRING | die Uhrzeit als `HH:MM:SS` — wie `TIME$()`, auch ohne Sekundenfeld — bisher `GUI_TIME$` |
| `GUI_SET_TIME(tp, time$)` | — | Uhrzeit setzen (`HH:MM` oder `HH:MM:SS`; krumme Werte sind ein Fehler) |
| `GUI_TIMEPICKER_SET(tp, key$, value)` | — | `sekunden` (drittes Feld) und `schritt` (Schrittweite der Minute) |
| `GUI_TIMEPICKER_GET(tp, key$)` | Zahl | liest jede Einstellung von `GUI_TIMEPICKER_SET` zurück (Schalter als 1/0) |
| `GUI_ACCORDION(win, x, y, w, h)` | GUI_WIDGET | **Akkordeon**: Abschnitte mit Kopf, die auf- und zuklappen; was darunter liegt, rückt beim Aufklappen nach unten |
| `GUI_ACCORDION_ADD(acc, title$)` | INTEGER | einen Abschnitt anhängen (zu), liefert seine Nummer |
| `GUI_ACCORDION_ADD_WIDGET(acc, widget, section)` | — | ein Widget in einen Abschnitt legen; seine Lage gilt ab dem Abschnitt (unter dem Kopf) |
| `GUI_ACCORDION_OPEN(acc, section, on)` | — | einen Abschnitt auf- oder zuklappen; ohne `mehrere` schließt Aufklappen die anderen |
| `GUI_ACCORDION_IS_OPEN(acc, section)` | BOOLEAN | ist der Abschnitt offen? |
| `GUI_ACCORDION_COUNT(acc)` | INTEGER | wie viele Abschnitte es gibt |
| `GUI_ACCORDION_TITLE$(acc, section)` / `GUI_ACCORDION_SET_TITLE(acc, section, title$)` | STRING / — | Kopf eines Abschnitts lesen und setzen |
| `GUI_ACCORDION_SET_HEIGHT(acc, section, px)` | — | feste Höhe eines offenen Abschnitts (0 = nach Inhalt) |
| `GUI_ACCORDION_SET(acc, key$, value)` | — | `mehrere`: mehrere Abschnitte zugleich offen (aus per Vorgabe) |
| `GUI_ACCORDION_GET(acc, key$)` | Zahl | liest jede Einstellung von `GUI_ACCORDION_SET` zurück (Schalter als 1/0) |
| `GUI_ACCORDION_TOGGLED(acc)` | INTEGER | welcher Abschnitt in diesem Bild umgeklappt wurde (-1 = keiner) |
| `GUI_WIZARD(win, x, y, w, h)` | GUI_WIDGET | **Assistent**: Schritte mit Schrittanzeige und Zurück/Weiter/Fertig/Abbrechen |
| `GUI_WIZARD_ADD(wz, title$)` | INTEGER | einen Schritt anhängen, liefert seine Nummer |
| `GUI_WIZARD_ADD_WIDGET(wz, widget, step)` | — | ein Widget auf einen Schritt legen; es behält seine Lage im Fenster |
| `GUI_WIZARD_STEP(wz)` / `GUI_WIZARD_SET_STEP(wz, step)` | INTEGER / — | aktuellen Schritt lesen und setzen |
| `GUI_WIZARD_COUNT(wz)` | INTEGER | wie viele Schritte es gibt |
| `GUI_WIZARD_NEXT(wz)` | BOOLEAN | wie der Knopf Weiter (auf dem letzten Schritt: Fertig); FALSE, wenn gesperrt oder die Prüfung scheitert. Die Ausnahme von „vom Programm gesetzt ist keine Bedienung“: wie ein Druck auf den Knopf meldet es `GUI_CHANGED`/`GUI_WIZARD_FINISHED` und ruft `on_change`/`on_click` -- zum stillen Setzen `GUI_WIZARD_SET_STEP` |
| `GUI_WIZARD_BACK(wz)` | BOOLEAN | wie der Knopf Zurück, mit Ereignis wie `GUI_WIZARD_NEXT`; FALSE auf dem ersten Schritt |
| `GUI_WIZARD_ENABLE_NEXT(wz, on)` | — | Weiter/Fertig sperren oder freigeben |
| `GUI_WIZARD_CHANGED(wz)` | BOOLEAN | in diesem Bild den Schritt gewechselt? |
| `GUI_WIZARD_FINISHED(wz)` | BOOLEAN | in diesem Bild Fertig gedrückt? |
| `GUI_WIZARD_CANCELLED(wz)` | BOOLEAN | in diesem Bild Abbrechen gedrückt? |
| `GUI_WIZARD_LABELS(wz, back$, next$, finish$, cancel$)` | — | Beschriftung der vier Knöpfe (etwa für eine englische Oberfläche) |
| `GUI_WIZARD_SET(wz, key$, value)` | — | `pruefen`: Weiter erst, wenn die Felder dieses Schritts ihre `GUI_RULE`n erfüllen |
| `GUI_WIZARD_GET(wz, key$)` | Zahl | liest jede Einstellung von `GUI_WIZARD_SET` zurück (Schalter als 1/0) |
| `GUI_TREETABLE(win, x, y, w, h [, header])` | GUI_WIDGET | **Baumtabelle**: Tabelle, deren Zeilen einen Baum bilden (Einzug und Dreieck in der ersten Spalte) |
| `GUI_TREETABLE_ADD(tt, parent, cells)` | INTEGER | eine Zeile unter `parent` anhängen (-1 = oben); liefert die Datenzeile |
| `GUI_TREETABLE_EXPAND(tt, row, on)` | — | eine Zeile auf- oder zuklappen |
| `GUI_TREETABLE_EXPAND_ALL(tt, on)` | — | alles auf- oder zuklappen |
| `GUI_TREETABLE_EXPANDED(tt, row)` | BOOLEAN | ist die Zeile aufgeklappt? |
| `GUI_TREETABLE_PARENT(tt, row)` | INTEGER | Elternzeile (-1 = oben) |
| `GUI_TREETABLE_LEVEL(tt, row)` | INTEGER | Tiefe im Baum (0 = oben) |
| `GUI_TREETABLE_SET_PARENT(tt, row, parent)` | — | eine Zeile umhängen; unter sich selbst oder einen Nachkommen ist ein Fehler |
| `GUI_TABLE_HEADERS(tbl, headers)` | — | Spaltentitel setzen (1D ARRAY OF STRING) |
| `GUI_TABLE_ROWS(tbl, cells)` | — | Datenzeilen setzen (2D ARRAY OF STRING) |
| `GUI_TABLE_COL_WIDTHS(tbl, widths)` | — | Spaltenbreiten (1D ARRAY OF INTEGER; NIL = Auto) |
| `GUI_TABLE_GET_COL_WIDTHS(tbl)` | ARRAY OF INTEGER | die Breiten, die gerade gelten (eigene oder verteilte), je Datenspalte |
| `GUI_TABLE_SELECTED(tbl)` | INTEGER | selektierte Zeile (-1 wenn keine) |
| `GUI_TABLE_SET_SELECTED(tbl, row)` | — | Selektion setzen (-1 = keine) |
| `GUI_TABLE_CLICKED(tbl)` | INTEGER | in diesem Frame geklickte Zeile (-1) |
| `GUI_TABLE_ROW_COUNT(tbl)` | INTEGER | Anzahl Datenzeilen |
| `GUI_TABLE_ROW_RECT(tbl, row)` | TUPLE | wo die Datenzeile `row` gerade steht (x, y, b, h), logisch auf dem Schirm wie `GUI_WINDOW_GET_X` (dorthin legt man Fenster und Popups; die Lage im Fenster ist das minus `GUI_WINDOW_GET_X`/`_Y` und die Titelleiste); weggefiltert (0, 0, 0, 0) (bis 2026.53 in Bildschirmpunkten) |
| `GUI_TABLE_ROW_SCREEN_RECT(tbl, row)` | TUPLE | wo die Datenzeile `row` gerade steht (x, y, b, h), in Bildschirmpunkten wie `GUI_HIT_TEST`, nach Sortierung, Filter und Rollen; weggefiltert (0, 0, 0, 0) -- für Prüfungen mit echten Klicks und Bildern |
| `GUI_UPDATE()` | — | **Pflicht** pro Frame: Maus/Tasten verarbeiten |
| `GUI_DRAW([on_top])` | — | alle Fenster zeichnen (hinten→vorne); `on_top`=FALSE lässt Kontextmenü und Tooltip weg |
| `GUI_DRAW_TOP()` | — | nur was über allen Fenstern liegt: offenes Menü (Leiste oder Kontext), offene Klappliste, Tooltip |
| `GUI_DRAW_WINDOW(win)` | — | EIN Fenster noch einmal zeichnen, über allem, was seit `GUI_DRAW` dazugekommen ist |
| `GUI_CLICKED(widget)` | BOOLEAN | in diesem Frame angeklickt? Gilt für Button, Menü-Eintrag, **Checkbox, Toggle und Radio** und für einen Klick auf einen Listeneintrag -- auch auf den schon gewählten |
| `GUI_CHANGED(widget)` | BOOLEAN | hat die **Bedienung** das Widget im letzten `GUI_UPDATE` geändert (Auswahl -- auch der Knoten eines Baums --, Wert, Text, Haken)? Was das Programm selbst setzt, zählt nicht. Der erste Aufruf beginnt zu beobachten und liefert FALSE |
| `GUI_GET_CHECKED(widget)` | BOOLEAN | Checkbox-Zustand — bisher `GUI_CHECKED` |
| `GUI_GET_VALUE(widget)` | FLOAT | Slider-Wert — bisher `GUI_VALUE` |
| `GUI_GET_TEXT$(widget)` | STRING | Text (Label/Button/TextInput) — bisher `GUI_TEXT` |
| `GUI_HOVERED(widget)` | BOOLEAN | Maus über dem Widget? |
| `GUI_SET_TEXT(widget, text$)` | — | Text setzen |
| `GUI_SET_TOOLTIP(widget, text$)` | — | Hover-Hilfetext (mehrzeilig via `\n`; "" entfernt ihn) — bisher `GUI_TOOLTIP` |
| `GUI_GET_TOOLTIP$(widget)` | STRING | der gesetzte Hilfetext ("" ohne) — bisher `GUI_TOOLTIP$` |
| `GUI_SET_CHECKED(widget, flag)` | — | Checkbox setzen |
| `GUI_SET_VALUE(widget, value)` | — | Slider-Wert setzen (wird geclamped) |
| `GUI_ON_CLICK(widget, handler)` | — | FUNCREF-Callback bei Klick (Button/Checkbox) |
| `GUI_ON_CHANGE(widget, handler)` | — | FUNCREF-Callback bei Wertänderung (Slider/TextInput/Checkbox/Table-Selektion) |
| `GUI_THEME(accent)` | — | Akzentfarbe (RGB) umstellen (Kurzform) |
| `GUI_THEME_SET(key$, color)` / `GUI_THEME_GET(key$)` | — / INT | einzelne Theme-Farbe setzen/lesen |
| `GUI_THEME_PRESET(name$)` | — | Look: dark/light/retro/contrast + **modern_dark/modern_light** (rund + Schatten), auch deutsch (dunkel, hell, kontrast …) |
| `GUI_SYSTEM_DARK()` | BOOLEAN | steht das Betriebssystem auf dunkel? (Windows, macOS, GNOME; unbekannt = `FALSE`) |
| `GUI_SYSTEM_ACCENT()` | INTEGER | die Akzentfarbe des Betriebssystems, -1 wenn unbekannt |
| `GUI_SYSTEM_REDUCED_MOTION()` | BOOLEAN | will das Betriebssystem weniger Bewegung („Animationen reduzieren“; Windows, macOS, GNOME; unbekannt = `FALSE`)? |
| `GUI_METRIC_SET(key$, value)` / `GUI_METRIC_GET(key$)` | — / INT | Layout-Größe setzen/lesen |
| `GUI_SET_COLOR(widget, role$, color)` | — | eine Farbe pro Widget (bg/fg/border/accent, bei Knöpfen auch hover/pressed; -1 entfernt) |
| `GUI_RESET()` | — | Fenster/Widgets löschen + Theme/Metriken zurücksetzen |

**Ein Druck gehört dem Fenster, das oben liegt:** ein Textbereich mit Fokus reagiert nur auf einen Druck, der in ihm beginnt und dessen Fenster dort oben liegt — eine Liste über dem Code lässt sich anklicken und ziehen, ohne dass darunter die Marke springt oder Text markiert wird.

**Tooltips:** `GUI_TOOLTIP(widget, text$)` hängt einem beliebigen Widget einen Hilfetext an. Er erscheint automatisch, sobald die Maus ~0,5 s ruhig über dem Widget verweilt (nur im obersten Fenster; liegt ein modales Fenster davor, zeigt nur dieses Tipps), und folgt dem Cursor am Bildschirmrand abgeklemmt. `\n` macht mehrere Zeilen; `""` entfernt den Tooltip wieder. Bewegung oder ein Mausklick setzt die Verweilzeit zurück.

### Menüs

| Funktion | Rückgabe | Zweck |
|---|---|---|
| `GUI_MENU(win, label$)` | Menü-Handle | Top-Level-Menü in der **Menüleiste** (z. B. „Datei") |
| `GUI_CONTEXT(win)` | Menü-Handle | **Kontextmenü** (per Rechtsklick im Fenster) |
| `GUI_CONTEXT_TABS(menu)` | — | Kontextmenü an die Reiterleiste des Fensters binden: es öffnet beim Rechtsklick auf einen Reiter |
| `GUI_TAB_CONTEXT(win)` | INTEGER | auf welchem Reiter das Kontextmenü der Reiterleiste zuletzt aufging (-1 = noch nie) |
| `GUI_CONTEXT_WIDGET(menu, widget)` | — | Kontextmenü an ein Widget binden: es öffnet nur beim Rechtsklick darauf (Liste, Baum, Tabelle wählen dabei ihre Zeile, ein Textbereich setzt die Marke; nicht in seiner Nummernspalte, die gehört `GUI_TEXTAREA_GUTTER_CLICKED`); `-1` bindet es wieder ans Fenster |
| `GUI_SUBMENU(menu, label$)` | Menü-Handle | **Untermenü** — öffnet beim Überfahren rechts daneben, beliebig tief |
| `GUI_MENU_ITEM(menu, label$[, shortcut$])` | Item-Handle | Eintrag anhängen — Handle für `GUI_CLICKED`; `shortcut$` z. B. `"Strg+S"` |
| `GUI_MENU_SEPARATOR(menu)` | — | Trennlinie anhängen |
| `GUI_MENU_FREE(menu)` | — | das Menü samt Einträgen freigeben (Leiste, Kontext, Untermenü): es verschwindet, seine Handles melden sich als freigegeben; doppelt still |
| `GUI_MENU_SET_SHORTCUT(item, shortcut$)` | — | Kürzel setzen oder mit `""` entfernen — bisher `GUI_MENU_SHORTCUT` |
| `GUI_MENU_SET_ENABLED(item, on)` | — | Eintrag sperren (grau, kein Klick, kein Kürzel) oder freigeben — bisher `GUI_MENU_ENABLE` |
| `GUI_MENU_ENABLED(item)` | BOOLEAN | ist der Eintrag bedienbar? |
| `GUI_MENU_SET_CHECKED(item, on)` | — | macht den Eintrag zum **Häkchen-Eintrag** und setzt ihn; ein Klick kippt ihn danach selbst — bisher `GUI_MENU_CHECK` |
| `GUI_MENU_CHECKED(item)` | BOOLEAN | Zustand des Häkchens |
| `GUI_MENU_SET_ICON(item, image)` | — | Sinnbild links vom Text (Name eines eingebauten Sinnbilds oder Textur-Handle wie bei `GUI_ICON_BUTTON`, -1 entfernt) — bisher `GUI_MENU_ICON` |
| `GUI_MENU_IS_OPEN()` | BOOLEAN | steht ein Menü offen (Leiste, Untermenü, Kontextmenü)? Dann gehören die Tasten ihm: wer `KEY_HIT` fragt, fragt vorher hier, nach `GUI_UPDATE`. Auch noch `TRUE` in dem Bild, in dem eine Taste oder ein Klick das Menü schließt |
| `GUI_MENU_SET_TEXT(item, label$)` | — | Beschriftung ändern („Pause" / „Weiter") — bisher `GUI_MENU_TEXT` |

Klick-Auswertung wie bei Buttons über `GUI_CLICKED(item)`. Die Menüleiste schiebt den Fensterinhalt automatisch nach unten; Klick auf ein Menü öffnet das Dropdown, Klick daneben schließt es. Komplettes Beispiel: [`examples/129_gui_menu.dh`](../examples/129_gui_menu.dh).

**Bedienung wie bei der Liste** (seit 2026-09-23):

* **Kontextmenüs** lassen sich per Tastatur bedienen wie die Menüleiste:
  `↑`/`↓` laufen, `→` öffnet ein Untermenü, `←` schließt es, `ENTER`
  wählt, `ESC` schließt — ohne den Abbrechen-Knopf des Fensters zu drücken.
  Solange ein Menü offen ist, gehören ihm die Tasten.
* **`POS1`/`ENDE`** springen auf den ersten bzw. letzten bedienbaren Eintrag.
* **Tippen springt**: der Anfangsbuchstabe markiert den nächsten Eintrag,
  der so anfängt. Ist er **eindeutig**, wird der Eintrag gleich ausgelöst
  (bzw. sein Untermenü geöffnet) — wie in jedem Menü ohne unterstrichene
  Buchstaben.
* **Am Bildschirmrand** weicht ein Popup aus: ein Kontextmenü steht dann
  links bzw. über der Maus statt aus dem Bild zu laufen, ein Untermenü klappt
  links vom Elternmenü auf, ein Leistenmenü rückt nach links.

**Tastenkürzel** stehen rechts im Eintrag und werden jedes Bild geprüft — auch bei geschlossenem Menü, und **in allen sichtbaren Fenstern des Programms**: zuerst im Fenster mit Fokus, dann in den übrigen von oben nach unten. Ein Programm mit Werkzeugleiste links und Inspektor rechts hat ein Menü, und `Strg+S` sichert auch dann, wenn der letzte Klick in den Inspektor ging (bis 2026-09-07 galt ein Kürzel nur im Fenster mit Fokus — drei Editoren mussten sich nach jedem Knopf den Fokus zurückholen). Hat das Fokus-Fenster dasselbe Kürzel selbst, gewinnt es. Ein modales Fenster lässt nur seine eigenen Kürzel zu; ein Fenster im Entwurfsmodus (`GUI_WINDOW_DESIGN`) zählt nicht, seine Menüs sind Ansicht. Geschrieben werden sie, wie man sie liest: `Strg+S`, `Strg+Umschalt+O`, `Alt+Enter`, `F5`, `Entf`; englische Namen (`Ctrl`, `Shift`, `Delete`, `PageDown`) gehen auch. **`Plus` und `Minus`** (auch `Strg++` und `Strg+-`) sind keine einzelne Taste: raylib benennt Tasten nach ihrer Lage im US-Layout, und das „+“ einer deutschen Tastatur liegt dort, wo die US-Tastatur „]“ hat, ihr „-“ auf „/“ -- ein solches Kürzel trifft darum die Taste beider Belegungen und den Ziffernblock (`Strg+Plus`, `Strg+Minus`, `Strg+0` für den Zoom). **Buchstaben gelten nach der Belegung**: `Strg+Z` ist die Taste, auf der das Z steht — auf einer deutschen Tastatur liegt sie dort, wo die US-Tastatur das Y hat (bis 2026-10-01 nahm darum Strg+Y zurück und Strg+Z wiederholte, in jedem Textfeld). Das gilt für Menü-Kürzel und die Tasten der Textfelder (Strg+A/C/V/X/Z/Y/B/I/U); `KEYHIT`/`KEYPRESSED` mit einem Tastencode bleiben bei der Lage, ein Spiel will WASD dort, wo die Finger liegen; mit einem Buchstaben als Text (`KEYHIT("z")`) gilt auch dort die Belegung. Während eine Aufnahme läuft, gilt auch hier die Lage. Die Modifier müssen **genau** passen: ein bloßes S ist kein Strg+S. **Ohne Strg oder Alt gehört eine Taste dem Textfeld mit Fokus** — ein `Entf`-Kürzel löscht dort ein Zeichen, statt den Menüpunkt auszulösen; ohne Textfokus löst es aus. **Genauso gehört eine Taste dem Bedienelement mit Fokus, das sie selbst benutzt**: die Leertaste einem Knopf, Kästchen, Radio, Kippschalter, einer Liste oder Tabelle; die Pfeiltasten, Pos1, Ende und Bild auf/ab einem Regler, Drehknopf, Drehfeld, einer Liste, einem Baum oder Reiterwerk; Buchstaben und Ziffern einer Liste, einem Baum, einer Tabelle oder Klappliste (Tippen springt). Ein Programm mit `Leertaste` als Kürzel für Spielen/Stopp startet also nicht, während man ein Kästchen per Leertaste umschaltet -- bis 2026-10-11 tat es beides. **Ausgenommen sind F1 bis F12**: sie erzeugen nie Text und lösen auch aus dem Textfeld heraus aus (F5 startet in einer IDE aus dem Code-Feld). Ein gesperrter Eintrag hat kein Kürzel. Ein unbekannter Tastenname ist ein Fehler beim Anlegen, nicht ein Kürzel, das still nie feuert. **Ein Kürzel, das gefeuert hat, nimmt dem Textbereich die Taste weg** — sonst täte `Strg+Umschalt+Hoch` zwei Dinge: den Eintrag auslösen und die Auswahl eine Zeile hochschieben, und ein Befehl, der danach die Auswahl liest, sähe eine andere als die markierte.

### Strg+Rad gehört dem Programm

Das Mausrad rollt Listen, Tabellen, Bäume, Textbereiche, gesetzten Text,
rollende Panels und scrollbare Fenster -- aber **nicht mit gedrückter
Strg-Taste**: Strg+Rad heißt in jedem Editor „Zoom“, und rollte dabei auch
noch der Inhalt unter der Maus, spränge er bei jedem Schritt weg. Das Programm
fragt dann selbst: `IF KEYPRESSED(KEY_LCTRL) AND MOUSEWHEEL_Y() <> 0 THEN ...`.
Ein **Textbereich** rollt seit 2026-09-18 drei Zeilen je Schritt (vorher gar
nicht); die Marke holt den Ausschnitt nicht zurück, solange sie und der Text
sich nicht ändern -- eine Taste, die sie bewegt, zieht ihn wieder zu ihr.

**Untermenüs** entstehen mit `GUI_SUBMENU` und bekommen ihre Einträge wie jedes Menü; sie öffnen beim Überfahren und bleiben offen, solange man schräg hinüberfährt (erst ein anderer Eintrag derselben Ebene schließt sie). In der `.dhform` liegen sie **verschachtelt** am Eintrag (`items`), Kürzel als `shortcut`, Häkchen als `checkable`/`checked`. Eingebaute Sinnbilder stehen als `symbol` darin; Bilder sind Textur-Handles und werden wie bei `GUI_IMAGE` nicht gespeichert. Im Drachenhauch Studio entstehen sie im Menü-Editor.

### Reiter (Tabs) + Tastatur-Navigation

| Funktion | Rückgabe | Zweck |
|---|---|---|
| `GUI_TABS(win, labels)` | — | Reiter-Leiste anlegen (`labels` = ARRAY/TUPLE von Strings); aktiver Reiter → 0 |
| `GUI_SET_TAB(widget, page)` | — | Widget einem Reiter zuordnen (`-1` = auf allen Reitern sichtbar) |
| `GUI_GET_ACTIVE_TAB(win)` | INTEGER | aktiver Reiter-Index — bisher `GUI_ACTIVE_TAB` |
| `GUI_SET_ACTIVE_TAB(win, i)` | — | Reiter umschalten |

Nur die Widgets des aktiven Reiters (plus die mit `tab_page = -1`) werden gezeichnet und sind bedienbar. **Tastatur:** `TAB` / `SHIFT+TAB` wechselt den Fokus zwischen **allen bedienbaren Widgets** des aktiven Fensters — siehe [Bedienung ohne Maus](#bedienung-ohne-maus). Beispiel: [`examples/131_gui_tabs.dh`](../examples/131_gui_tabs.dh).

### Modale Dialoge

Native, blockierende Standarddialoge (kein IMPORT nötig — wie die Datei-Dialoge):

| Funktion | Rückgabe | Zweck |
|---|---|---|
| `GUI_MESSAGE(title$, text$)` | — | Info-Box mit OK |
| `GUI_CONFIRM(title$, text$[, style$])` | BOOLEAN | Rückfrage → `TRUE` bei Zustimmung |
| `GUI_RADIO(win, group$, text$, x, y)` | GUI_WIDGET | Auswahlknopf; alle mit derselben `group$` schliessen sich gegenseitig aus |
| `GUI_RADIO_SELECTED(radio)` | INTEGER | welcher der Gruppe ist gewaehlt? (Erstellungsreihenfolge ab 0, `-1` = keiner) |
| `GUI_DROPDOWN(win, x, y, w, h, items)` | GUI_WIDGET | aufklappende Auswahlliste; das Popup wird ueber allen anderen Widgets gezeichnet |
| `GUI_DROPDOWN_SELECTED(dd)` | INTEGER | Index der Auswahl (`-1` = keine) |
| `GUI_DROPDOWN_TEXT(dd)` | STRING | Text der Auswahl |
| `GUI_DROPDOWN_COUNT(dd)` / `GUI_DROPDOWN_ITEM(dd, i)` | INTEGER / STRING | wie viele Einträge, und Eintrag i (ab 0) |
| `GUI_DROPDOWN_SET_SELECTED(dd, i)` | — | Auswahl vom Programm aus setzen |
| `GUI_DROPDOWN_ITEMS(dd, items)` | — | Eintraege ersetzen — bisher `GUI_SET_DROPDOWN` |
| `GUI_DROPDOWN_PLACEHOLDER(dd, text$)` | — | Hinweis in der Box, solange nichts gewählt ist („Bitte wählen“) |
| `GUI_DROPDOWN_PLACEHOLDER$(dd)` | STRING | der gesetzte Hinweis (`""` = keiner) |
| `GUI_DROPDOWN_SET(dd, key$, value)` | — | Einstellung der Klappliste; `bearbeitbar` = in das Feld darf getippt werden, auch was nicht in der Liste steht (Combobox) |
| `GUI_DROPDOWN_GET(dd, key$)` | Zahl | liest jede Einstellung von `GUI_DROPDOWN_SET` zurück (Schalter als 1/0) |
| `GUI_LISTBOX(win, x, y, w, h, items)` | GUI_WIDGET | scrollbare Auswahlliste (Mausrad scrollt; mit gedrückter Strg-Taste rollt kein Widget, siehe Abschnitt „Strg+Rad gehört dem Programm“) |
| `GUI_LISTBOX_SELECTED(lb)` | INTEGER | Index der Auswahl (`-1` = keine) |
| `GUI_LISTBOX_TEXT(lb)` | STRING | Text der Auswahl |
| `GUI_LISTBOX_SET_SELECTED(lb, i)` | — | Auswahl vom Programm aus setzen |
| `GUI_LISTBOX_ITEMS(lb, items)` | — | Eintraege ersetzen — bisher `GUI_SET_LISTBOX` |
| `GUI_LISTBOX_ADD(lb, text$[, pos])` / `GUI_LISTBOX_REMOVE(lb, i)` / `GUI_LISTBOX_CLEAR(lb)` | INTEGER / — / — | Einträge einzeln (auch bei Klapplisten); `pos` weglassen = hinten anhängen |
| `GUI_LISTBOX_COUNT(lb)` / `GUI_LISTBOX_ITEM(lb, i)` / `GUI_LISTBOX_SET_ITEM(lb, i, text$)` / `GUI_LISTBOX_MOVE(lb, from, to)` | — | zählen, lesen, umbeschriften, verschieben |
| `GUI_LISTBOX_SET(lb, key$, value)` | — | `mehrfachauswahl`, `kaestchen`, `bearbeitbar` (F2 benennt um) |
| `GUI_LISTBOX_GET(lb, key$)` | Zahl | liest jede Einstellung von `GUI_LISTBOX_SET` zurück (Schalter als 1/0) |
| `GUI_LISTBOX_SET_ICON(lb, i, image)` / `GUI_LISTBOX_SET_COLOR(lb, i, color)` | — | Sinnbild und Textfarbe je Eintrag (-1 = keins / Thema) — bisher `GUI_LISTBOX_ICON`, `GUI_LISTBOX_COLOR` |
| `GUI_LISTBOX_CHECKED(lb, i)` / `GUI_LISTBOX_SET_CHECKED(lb, i, on)` | BOOLEAN / — | Haken je Eintrag (mit `kaestchen`) |
| `GUI_LISTBOX_IS_SELECTED(lb, i)` / `GUI_LISTBOX_SELECT(lb, i, on)` / `GUI_LISTBOX_SEL_COUNT(lb)` / `GUI_LISTBOX_SEL_ROW(lb, k)` / `GUI_LISTBOX_CLEAR_SELECTION(lb)` | — | Mehrfachauswahl wie bei der Tabelle |
| `GUI_LISTBOX_SET_DATA(lb, i, value$)` | — | unsichtbarer Wert je Eintrag (eine ID, ein Pfad, ein Steuersatz) -- auch für Klapplisten; eine gebundene Klappliste mit Werten bindet den Wert statt der Nummer |
| `GUI_LISTBOX_DATA$(lb, i)` | STRING | den unsichtbaren Wert eines Eintrags lesen |
| `GUI_LISTBOX_FIND_DATA(lb, value$)` | INTEGER | erster Eintrag mit diesem Wert, -1 = keiner |
| `GUI_LISTBOX_DETAIL(lb, i, text$)` | — | Zusatztext rechts im Eintrag, gedämpft (Kürzel, Größe, Zeilennummer) |
| `GUI_LISTBOX_ITEM_RECT(lb, i)` | TUPLE | wo Eintrag i steht (x, y, b, h), logisch auf dem Schirm wie `GUI_WINDOW_GET_X` (dorthin legt man Fenster und Popups; die Lage im Fenster ist das minus `GUI_WINDOW_GET_X`/`_Y` und die Titelleiste); weggefiltert (0, 0, 0, 0) (bis 2026.53 in Bildschirmpunkten) |
| `GUI_LISTBOX_ITEM_SCREEN_RECT(lb, i)` | TUPLE | wo Eintrag i auf dem Bildschirm steht (x, y, b, h), in Bildschirmpunkten wie `GUI_HIT_TEST`; weggefiltert (0, 0, 0, 0) -- für Prüfungen mit echten Klicks, die Zeilenhöhe hängt an Schrift und Stildatei |
| `GUI_LISTBOX_SET_TIP(lb, i, text$)` | — | Tooltip je Eintrag. Ohne ihn zeigt ein Eintrag, der nicht in die Zeile passt (er endet mit „...“), beim Überfahren seinen ganzen Text — bisher `GUI_LISTBOX_TIP` |
| `GUI_LISTBOX_SET_ENABLED(lb, i, on)` | — | Eintrag sperren: sichtbar, aber weder anklickbar noch mit Pfeilen erreichbar — bisher `GUI_LISTBOX_ENABLE` |
| `GUI_LISTBOX_ENABLED(lb, i)` | BOOLEAN | ob ein Eintrag wählbar ist |
| `GUI_LISTBOX_HEADER(lb, i, on)` | — | Eintrag zum Gruppenkopf machen: gliedert, ist nicht wählbar |
| `GUI_LISTBOX_FILTER(lb, text$)` | — | nur Einträge zeigen, deren Text oder Zusatztext den Teiltext enthält (leer = alle) |
| `GUI_LISTBOX_GET_FILTER$(lb)` | STRING | der aktuelle Filter |
| `GUI_LISTBOX_VIEW_COUNT(lb)` | INTEGER | Zahl der sichtbaren Zeilen |
| `GUI_LISTBOX_VIEW_ROW(lb, k)` | INTEGER | die k-te sichtbare Zeile als Eintragsnummer, -1 = keine |
| `GUI_LISTBOX_PLACEHOLDER(lb, text$)` | — | Hinweis, der erscheint, wenn nichts zu sehen ist |
| `GUI_LISTBOX_PLACEHOLDER$(lb)` | STRING | der gesetzte Hinweis (`""` = keiner) |
| `GUI_LISTBOX_SPANS(lb, entry, starts, lengths, colors)` | — | Abschnitte eines Eintrags einfärben (Zeichen ab 0, drei gleich lange ARRAY OF INTEGER; leer nimmt sie weg) -- etwa das Schlüsselwort in einer, den Namen in einer anderen Farbe. Auf der Auswahl und gesperrt gilt eine Farbe. Die Zeilenhöhe einer Liste folgt ihrer Schrift (`GUI_SET_FONT_SIZE`) |
| `GUI_LISTBOX_SORT(lb[, descending])` | — | natürlich sortieren („Datei 9“ vor „Datei 10“), innerhalb der Gruppen |
| `GUI_LISTBOX_FIND(lb, text$[, from])` | INTEGER | nächster Eintrag ab `from`, der den Teiltext enthält, -1 = keiner |
| `GUI_LISTBOX_SCROLL_TO(lb, i)` | — | so rollen, dass der Eintrag zu sehen ist |
| `GUI_LISTBOX_EDIT(lb, i)` | — | Eintrag i umbenennen: Eingabefeld über der Zeile, alles markiert |
| `GUI_LISTBOX_EDITED(lb)` | INTEGER | in diesem Bild umbenannter Eintrag, -1 = keiner |
| `GUI_LISTBOX_EDITING(lb)` | INTEGER | Eintrag, der gerade umbenannt wird, -1 = keiner |
| `GUI_DOUBLE_CLICKED(lb)` | BOOLEAN | Doppelklick (oder Enter) auf einen Eintrag, ein Bild lang; auch für Tabellen, Bäume und Kacheln (`GUI_CARD`) |
| `GUI_IMAGE(win, x, y, w, h, image)` | GUI_WIDGET | Bild oder Symbol im Fenster |
| `GUI_SET_IMAGE(widget, image)` | — | Bild austauschen (auch das einer Kachel) |
| `GUI_CARD(win, x, y, w, h, image[, title$[, text$]])` | GUI_WIDGET | Kachel: Bild oben, Titel, Beschreibung -- das Ganze ist ein Knopf (`GUI_CLICKED`, Enter/Leertaste); `image` -1 = ohne |
| `GUI_CARD_SET_TEXT(card, text$)` | — | Beschreibung einer Kachel setzen (den Titel setzt `GUI_SET_TEXT`) |
| `GUI_CARD_TEXT$(card)` | STRING | Beschreibung einer Kachel |
| `GUI_CANVAS(win, x, y, w, h)` | GUI_WIDGET | freie Zeichenflaeche -- hinein malt man mit den normalen Zeichenbefehlen, **nach** `GUI_DRAW` |
| `GUI_CANVAS_X(canvas)` / `GUI_CANVAS_Y(canvas)` / `GUI_CANVAS_W(canvas)` / `GUI_CANVAS_H(canvas)` | INTEGER | Lage und Größe der Fläche, logisch auf dem Schirm wie `GUI_WINDOW_GET_X` (dorthin legt man Fenster und Popups; die Lage im Fenster ist das minus `GUI_WINDOW_GET_X`/`_Y` und die Titelleiste) -- zum Zeichnen die `_SCREEN_`-Fassung (bis 2026.53 lieferten diese Pixel) |
| `GUI_CANVAS_SCREEN_X(canvas)` / `GUI_CANVAS_SCREEN_Y(canvas)` | INTEGER | **absolute** Bildschirmposition der Flaeche (wandert mit dem Fenster) |
| `GUI_CANVAS_SCREEN_W(canvas)` / `GUI_CANVAS_SCREEN_H(canvas)` | INTEGER | Groesse der Flaeche |
| `GUI_CANVAS_BEGIN(canvas)` / `GUI_CANVAS_END()` | — | die Zeichenbefehle dazwischen gehen in die Flaeche: zugeschnitten auf sie, und steht sie in einem echten Fenster, in dessen Bild |
| `GUI_CANVAS_MOUSE(canvas)` | TUPLE | (x, y, gedrueckt): der Zeiger relativ zur Flaeche und die linke Taste -- auch in einem echten Fenster |
| `GUI_SET_ENABLED(widget, on)` | — | Widget bedienbar machen oder sperren (gesperrt = ausgegraut, nimmt keine Klicks) |
| `GUI_GET_ENABLED(widget)` | BOOLEAN | ist es bedienbar? — bisher `GUI_ENABLED` |
| `GUI_SET_FONT(widget, font)` | — | eigene Schrift fuer dieses Widget |
| `GUI_FONT(font [, size])` | — | die eigene Schrift der ganzen gui: gemessen und gezeichnet wird mit ihr, egal welche Schrift das Programm gerade mit `SETFONT` aktiv hat (ohne `size` die aktuelle Textgröße); `-1` = die aktive des Programms, auch die Pixelschrift (ohne `GUI_FONT` und ohne `SETFONT` nimmt die gui die eingebaute Sans) |
| `GUI_GET_FONT()` | TUPLE | `(font, groesse)` der eigenen Schrift, `(-1, 0)` ohne — bisher `GUI_FONT_GET` |
| `GUI_SET_FONT_SIZE(widget, px)` | — | eigene Schriftgroesse fuer dieses Widget |
| `GUI_GET_FONT_SIZE(widget)` | INTEGER | die eigene Schriftgröße, 0 = die des Themas |
| `GUI_SET_FONT_STYLE(widget, style$)` | — | Schriftstil fuer dieses Widget: `fett`, `kursiv`, `unterstrichen`, `durchgestrichen`, verbunden mit `+`; `"normal"` nimmt ihn weg. Echte Schnitte, wo es sie als Datei gibt, sonst nachgebildet |
| `GUI_GET_FONT_STYLE$(widget)` | STRING | der Stil des Widgets, englisch, z. B. `"bold+underline"` |
| `GUI_STYLE_SET(name$, prop$, value)` | — | benannten Stil festlegen (`bg`, `fg`, `border`, `accent`, `hover`, `pressed`, `font`, `font_size`) |
| `GUI_STYLE_GET(name$, prop$)` | INTEGER | ein Wert des Stils, -1 wenn er ihn nicht setzt (unbekannter Stil = Fehler) |
| `GUI_APPLY_STYLE(widget, name$)` | — | einen benannten Stil auf ein Widget uebertragen -- spart, ihn Widget fuer Widget zu wiederholen |
| `GUI_STYLESHEET(text$)` | — | eine Stildatei setzen: Regeln nach Art, Klasse, Name und Zustand wie in CSS ("" = keine) -- siehe [Stildatei](#7-stildatei-regeln-nach-art-klasse-name-und-zustand) |
| `GUI_STYLESHEET_LOAD(path$ [, watch])` | — | dasselbe aus einer Datei (üblich `.dhstil`); mit `watch` = `TRUE` lädt die gui sie neu, sobald sie gespeichert wird ([Abschnitt 9](#9-inspektor-stildatei-live-und-ruhige-bewegung)) |
| `GUI_STYLESHEET_ERROR$()` | STRING | der Fehler beim letzten Neuladen einer beobachteten Stildatei, `""` = in Ordnung |
| `GUI_STYLESHEET_CLOCK(time$)` | — | die Uhr für `@time`/`@datum` festhalten: `"12-24"`, `"21:30"`, `"12-24 21:30"` oder `"2026-12-24 21:30"` (ein fehlender Teil kommt von der echten Uhr); `""` = wieder die echte Uhr -- zum Ansehen eines Weihnachts- oder Nachtaussehens |
| `GUI_ADD_CLASS(widget, class$)` | — | eine Klasse anhängen; sie wirkt sofort und solange sie dran ist |
| `GUI_REMOVE_CLASS(widget, class$)` | — | eine Klasse wegnehmen |
| `GUI_HAS_CLASS(widget, class$)` | BOOLEAN | trägt das Widget die Klasse (die Knopfart zählt mit)? |
| `GUI_SET_NAME(widget, name$)` | — | der Name, den `#name` in der Stildatei meint |
| `GUI_GET_NAME$(widget)` | STRING | der Name des Widgets ("" = keiner) |
| `GUI_WINDOW_SET_NAME(win, name$)` | — | der Name eines Fensters, den `window#name` in der Stildatei meint ("" = keiner; steht in der `.dhform`) |
| `GUI_WINDOW_GET_NAME$(win)` | STRING | der Name des Fensters ("" = keiner) |
| `GUI_GET_COLOR(widget, role$)` | INTEGER | die Farbe, die `GUI_SET_COLOR` oder die Stildatei im jetzigen Zustand vorgeben (`bg`, `fg`, `border`, `accent`); -1 = das Thema entscheidet |
| `GUI_GET_Y(widget)` / `GUI_GET_W(widget)` / `GUI_GET_H(widget)` | INTEGER | Lage und Groesse des Widgets im Fenster (Gegenstueck zu `GUI_SET_BOUNDS`) |
| `GUI_WINDOW_GET_Y(win)` / `GUI_WINDOW_GET_W(win)` / `GUI_WINDOW_GET_H(win)` | INTEGER | Lage und Groesse des Fensters auf dem Bildschirm |
| `GUI_WINDOW_CONTENT_W(win)` / `GUI_WINDOW_CONTENT_H(win)` | INTEGER | Breite und Hoehe des Inhaltsbereichs unter Titel-, Menue- und Reiterleiste -- dort zaehlen die Widget-Koordinaten; so sitzt eine Statusleiste unten, ohne die Hoehe der Menueleiste zu raten |
| `GUI_TABLE_SET(tbl, key$, value)` | — | Einstellung der Tabelle setzen (`zebra`, `gitter`, `zeilenhoehe`, `filterzeile`, `feste_spalten`, ...) |
| `GUI_TABLE_GET(tbl, key$)` | Zahl | eine dieser Einstellungen zurücklesen, dazu `spalten` (Schalter als 1/0) |
| `GUI_TABLE_CLICKED_COL(tbl)` | INTEGER | welche Spalte wurde angeklickt? -- fuer Zellen der Art `knopf` |
| `GUI_TABLE_VIEW_COUNT(tbl)` | INTEGER | wie viele Zeilen sind gerade SICHTBAR? (nach Filtern) |
| `GUI_TABLE_VIEW_ROW(tbl, i)` | INTEGER | welche **Datenzeile** steht an sichtbarer Stelle `i`? -- Sortieren und Filtern stellen die Daten nicht um |
| `GUI_GRID(win, x, y, w, h, headers, rows = 0)` | GUI_WIDGET | **Gitter**: Tabelle im Zellmodus -- aktuelle Zelle, Bereich, Tippen bearbeitet, Strg+C/V als Tabulator-Text |

`stil$` beschriftet die Knöpfe: `"ok"` (Vorgabe) zeigt **OK/Abbrechen**,
`"janein"` zeigt **Ja/Nein**. Der Unterschied ist nicht kosmetisch — bei einer
Frage liest sich „Abbrechen" als „Dialog schließen", „Nein" als Antwort.
Faustregel: Anweisung („Löschen") → `"ok"`, Frage („Wirklich löschen?") → `"janein"`.

```basic
IF GUI_CONFIRM("Löschen", "Alle Einträge werden entfernt.") THEN GUI_SET_TEXT(ta, "")

IF GUI_CONFIRM("Sicherung einspielen?", "Alles seitdem geht verloren.", "janein") THEN
    GUI_MESSAGE("Fertig", "Sicherung eingespielt.")
END IF
```

Beide Dialoge **blockieren**, bis geantwortet wurde — das Fenster dahinter
zeichnet solange nicht. Für eine Rückfrage ist das richtig: niemand soll
weiterklicken können, während die Frage offen ist.

Beispiel mit TextArea + Dialogen: [`examples/132_gui_textarea.dh`](../examples/132_gui_textarea.dh).

#### `GUI_DIALOG` — derselbe Dialog, aber im eigenen Fenster

`GUI_MESSAGE`/`GUI_CONFIRM` öffnen einen **Kasten des Betriebssystems**. Das
ist die richtige Wahl für ein Werkzeug — er sieht aus wie alles andere auf
dem Rechner. Für ein Spiel im Vollbild ist er es oft nicht: er sprengt den
Look, erscheint als eigenes OS-Fenster, und im Web-Build gibt es ihn gar
nicht (`dialogs`-Feature).

`GUI_DIALOG` ist die Alternative **innerhalb** deines Fensters: dein Thema,
dein Maßstab, alles hinter ihm wird abgedunkelt und nimmt keine Klicks mehr
an.

| Funktion | Rückgabe | Zweck |
|---|---|---|
| `GUI_DIALOG(title$, text$[, style$])` | GUI_WINDOW | modalen Dialog öffnen (`"ok"` = Vorgabe, `"janein"`/`"yesno"` -- die Knöpfe in der Sprache der Laufzeit --, oder **eigene Knöpfe** mit `\|` getrennt: `"Speichern\|Verwerfen\|Abbrechen"`); höchstens 640 breit, längere Zeilen brechen an Wortgrenzen um |
| `GUI_PROMPT(title$, text$[, default$[, buttons$]])` | GUI_WINDOW | Frage **mit Eingabefeld** (Vorgabe markiert; ohne `buttons$` OK/Abbrechen) |
| `GUI_ANSWER(dialog)` | INTEGER | `0` = noch offen, sonst die **Nummer des Knopfs** (1-basiert): `1` = OK/Ja, `2` = Abbrechen/Nein |
| `GUI_DIALOG_TEXT(dialog)` | STRING | was in das Eingabefeld eines `GUI_PROMPT` getippt wurde — auch nach der Antwort |
| `GUI_MODAL()` | BOOLEAN | steht gerade ein Dialog oder ein modales Fenster? |
| `GUI_WINDOW_SET_MODAL(win, on)` | — | ein **eigenes** Fenster modal schalten: alles andere liegt hinter dem Schleier und nimmt keine Eingabe an — bisher `GUI_WINDOW_MODAL` |

**Eigene Knöpfe** (seit 2026-09-04): ein bis fünf Beschriftungen, mit `|`
getrennt. Die Antwort ist die Nummer des Knopfs. **Enter drückt den ersten,
ESC und das Schließen-Kreuz den letzten** — die Konvention jedes Systemdialogs,
Abbrechen steht rechts. Die Knopfbreite folgt der längsten Beschriftung.

**`GUI_PROMPT`** ist derselbe Dialog mit einem Eingabefeld zwischen Text und
Knöpfen; der Fokus liegt im Feld, die Vorgabe ist markiert (das erste Tippen
ersetzt sie), Enter ist OK. Den Text holt `GUI_DIALOG_TEXT(dialog)` — auch noch
in dem Bild, in dem `GUI_ANSWER` antwortet, und danach: der Handle bleibt gültig.

**`GUI_WINDOW_MODAL`** macht aus einem beliebigen eigenen Fenster einen Dialog
mit allem, was man hineinbaut (Kästchen, Schieber, Listen): Klicks daneben
werden verschluckt, Menü-Kürzel anderer Fenster schweigen, der Schleier liegt
über allem anderen. Anders als bei `GUI_DIALOG` **beendet ein Knopf im Fenster
nichts** — das Programm gibt frei, wenn es so weit ist (`GUI_WINDOW_MODAL(win,
FALSE)`), und Ausblenden oder Zerstören des Fensters gibt von selbst frei.
`GUI_WINDOW_DEFAULT`/`GUI_WINDOW_CANCEL` liefern Enter und ESC dazu. Den
Tastaturfokus nimmt das modale Fenster einem Widget dahinter weg und gibt ihn
beim Gehen zurück -- sonst bekäme eine Tabelle dahinter Enter als Doppelklick.
Beispiel: [`examples/193_gui_dialoge.dh`](../examples/193_gui_dialoge.dh).

`\n` im Text (`CHR$(10)`) trennt Zeilen; das Fenster passt sich Text und
Zeilenzahl an und wird auf dem Bildschirm zentriert.

```basic
DIM frage AS GUI_WINDOW
frage = -1                  ' -1 = gerade keiner offen

' ... im Spielablauf:
IF GUI_CLICKED(loeschen) AND frage < 0 THEN
    frage = GUI_DIALOG("Löschen", "Eintrag wirklich löschen?", "janein")
END IF

GUI_UPDATE()
IF frage >= 0 THEN
    IF GUI_ANSWER(frage) = 1 THEN eintrag_loeschen() : frage = -1
    IF GUI_ANSWER(frage) = 2 THEN frage = -1
END IF
```

> **Merk dir den offenen Dialog mit `-1` als „keiner".** Nicht mit `0` —
> Fenster-Handles zählen ab 0, und ausgerechnet die `0` ist das **erste
> Fenster deines Programms**. `GUI_ANSWER` auf einen negativen Handle
> liefert darum `0` („keine Antwort"), damit die Abfrage auch dann
> durchläuft, wenn gar kein Dialog steht.

**`GUI_DIALOG` blockiert nicht.** Es gibt dir ein Fenster zurück, und die
Antwort holst du dir mit `GUI_ANSWER` — genau wie einen Klick mit
`GUI_CLICKED`. Das ist kein Kompromiss, sondern die Bauweise des Moduls: ein
blockierender Dialog müsste mitten in deinem Bild eine eigene Zeichenschleife
drehen und dabei deinen Layer- und Render-Ziel-Zustand übernehmen.

> **Die Antwort gilt genau ein Bild** — wie `GUI_CLICKED`. Eine Antwort ist
> ein Ereignis, kein Zustand. Wer sie länger braucht, schreibt sie sich in
> eine Variable. Danach ist das Dialogfenster weg; sein Handle bleibt gültig,
> `GUI_ANSWER` liefert dann `0`.

**Wann welchen?**

| | `GUI_MESSAGE` / `GUI_CONFIRM` | `GUI_DIALOG` |
|---|---|---|
| Aussehen | Kasten des Betriebssystems | dein Thema, dein Maßstab |
| Ablauf | blockiert, liefert die Antwort direkt | läuft weiter, Antwort per `GUI_ANSWER` |
| Web-Build | nein | ja |
| passt zu | Werkzeug, Editor | Spiel, Vollbild-Anwendung |

Demo für alle drei Neuerungen (Tastatur, Maßstab, Dialog):
[`examples/182_gui_tastatur_massstab.dh`](../examples/182_gui_tastatur_massstab.dh).

`labels` ist ein `ARRAY OF STRING` — am einfachsten via `SPLIT$`:

```basic
DIM tabs AS ARRAY OF STRING : tabs = SPLIT$("Allgemein|Konto", "|")
GUI_TABS(win, tabs)
DIM nameI AS GUI_WIDGET : nameI = GUI_TEXTINPUT(win, 24, 44, 400, 32, "Name ...")
GUI_SET_TAB(nameI, 0)                 ' nur auf Reiter "Allgemein"
DIM ok AS GUI_WIDGET : ok = GUI_BUTTON(win, "OK", 24, 300, 200, 38)   ' ohne SET_TAB -> immer sichtbar
```

```basic
DIM mFile AS INTEGER : mFile = GUI_MENU(win, "Datei")
DIM miOpen AS INTEGER : miOpen = GUI_MENU_ITEM(mFile, "Öffnen ...")
GUI_MENU_SEPARATOR(mFile)
DIM miQuit AS INTEGER : miQuit = GUI_MENU_ITEM(mFile, "Beenden")
' ... in der Schleife:
IF GUI_CLICKED(miOpen) THEN ...
```

## Externe Typen

`gui` registriert zwei Typen, die du mit `DIM` deklarieren kannst:

```basic
DIM win AS GUI_WINDOW
DIM btn AS GUI_WIDGET
```

Alle Widgets (Button, Label, Checkbox, …) haben denselben Typ `GUI_WIDGET` —
welcher Art ein Widget ist, ergibt sich aus der Konstruktor-Funktion.

## Konzept: ein Aufbau, dann Polling pro Frame

```basic
IMPORT "gui"
SCREEN(480, 360, "GUI", 2)

' --- einmaliger Aufbau ---
DIM win AS GUI_WINDOW
win = GUI_WINDOW("Einstellungen", 80, 50, 300, 220)
GUI_WINDOW_MOVABLE(win, TRUE)
GUI_WINDOW_CLOSABLE(win, TRUE)

DIM ok AS GUI_WIDGET
ok = GUI_BUTTON(win, "Start", 20, 150, 110, 32)
DIM snd AS GUI_WIDGET
snd = GUI_CHECKBOX(win, "Sound an", 20, 60, TRUE)

' --- Frame-Schleife ---
WHILE NOT QUITREQUESTED()
    CLS(&H101828)
    GUI_UPDATE()                 ' Maus/Tasten: Hover, Klick, Drag, Fokus, Z-Order
    GUI_DRAW()                   ' alle Fenster hinten→vorne

    IF GUI_CLICKED(ok) THEN
        DIM an AS BOOLEAN
        an = GUI_CHECKED(snd)
        PRINT "Start, Sound=" + STR$(an)
    END IF
    IF GUI_WINDOW_CLOSED(win) THEN BREAK

    FLIP()
    SLEEP(16)
WEND
```

`GUI_UPDATE()` muss **vor** `GUI_DRAW()` und vor den Polling-Abfragen stehen —
es verarbeitet die Maus-/Tasten-Events dieses Frames und setzt die internen
Flags (geklickt, gehovert, Slider-Wert, Fokus, Fenster-Z-Order).

## Koordinaten

Widget-Koordinaten `(x, y)` sind **relativ zum Client-Bereich** ihres
Fensters (unterhalb der 22 px hohen Titelleiste). Verschiebt sich das Fenster,
wandern die Widgets automatisch mit.

## Fenster

```basic
GUI_WINDOW(titel$, x, y, w, h) -> GUI_WINDOW
```

Legt ein Fenster an und gibt es zurück. Neue Fenster erscheinen **oben**
(vorderste Z-Order). Ein Klick in ein Fenster bringt es nach vorne.

- `GUI_WINDOW_MOVABLE(win, TRUE)` — Drag an der Titelleiste (Default: TRUE)
- `GUI_WINDOW_CLOSABLE(win, TRUE)` — Schließen-Button (×) oben rechts
- `GUI_WINDOW_VISIBLE(win, FALSE)` — aus-/einblenden (Einblenden setzt das
  Geschlossen-Flag zurück)
- `GUI_WINDOW_CLOSED(win)` — TRUE sobald der ×-Button gedrückt wurde (bleibt
  TRUE bis das Fenster wieder sichtbar gesetzt wird)

### Als echtes OS-Fenster

Ein gui-Fenster lebt im Fenster des Programms. `GUI_WINDOW_NATIVE(win, TRUE)`
macht es zu einem **eigenen Fenster des Systems** -- mit Titelleiste und
Kreuz des Systems, eigenem Eintrag in der Taskleiste, frei über den Rand
und auf den zweiten Monitor zu ziehen. Alles andere bleibt: dieselben
Widgets, Ereignisse, Stildatei und Daten, denn es ist dasselbe Programm.

```basic
IMPORT "gui"
SCREEN(800, 600, "Editor")
DIM haupt AS GUI_WINDOW : haupt = GUI_WINDOW("Dokument", 10, 10, 500, 400)
DIM palette AS GUI_WINDOW : palette = GUI_WINDOW("Werkzeuge", 520, 10, 220, 300)
GUI_WINDOW_CLOSABLE(palette, TRUE)
DIM pinsel AS GUI_WIDGET : pinsel = GUI_BUTTON(palette, "Pinsel", 10, 10, 120, 30)
IF NOT GUI_WINDOW_NATIVE(palette, TRUE) THEN PRINT "bleibt im Hauptfenster"
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(pinsel) THEN PRINT "Pinsel gewählt"
    CLS(0) : GUI_DRAW() : FLIP()
WEND
```

- Es erscheint dort, wo es im Hauptfenster stand, so groß wie das
  gui-Fenster. Die Titelleiste gibt das System, die eigene der gui fällt
  weg. `GUI_WINDOW_SET_BOUNDS` verschiebt und vergrößert das OS-Fenster.
- Das **Kreuz des Systems** (und Alt+F4) wirkt wie das Kreuz der gui:
  `GUI_WINDOW_CLOSED` meldet es, nur wenn `GUI_WINDOW_CLOSABLE` an ist.
  Zieht der Nutzer es größer, wächst das gui-Fenster mit (bei
  `GUI_WINDOW_RESIZABLE`).
- Klicks im nativen Fenster treffen nur seine Widgets, Klicks im
  Hauptfenster nie das native. Getipptes landet in dem Fenster, das den
  Fokus des Systems hat. `MOUSEX`/`MOUSEY` des Programms bleiben beim
  Hauptfenster.
- `GUI_WINDOW_NATIVE(win, FALSE)` holt es zurück, an seine alte Stelle
  und mit seinem alten Rahmen; `GUI_WINDOW_DESTROY` schließt auch das
  OS-Fenster.
- **Rückfall:** wo es keine echten Fenster gibt, liefert der Befehl
  `FALSE` und das Fenster bleibt, wie es war -- im Browser, ohne
  Bildschirm (vor `SCREEN`), unter macOS (dort noch nicht geprüft) und mit
  `DHRT_NO_NATIVE_WINDOWS=1`. Ein Programm läuft also überall gleich.
- **Modal** (`GUI_WINDOW_MODAL(win, TRUE)`) wird das Hauptfenster sein
  **Besitzer** (Windows; unter Linux mit X11 `WM_TRANSIENT_FOR`): der
  Dialog bleibt darüber und hat keinen eigenen Eintrag in der Taskleiste, das Hauptfenster ist abgedunkelt, ein
  Klick hinein erreicht nichts und holt den Dialog nach vorn. Enter und
  ESC drücken Standard- und Abbrechen-Knopf wie sonst.
- Kontextmenü, Hilfetext, Vorschläge, aufgeklappter Monat, Zellauswahl und
  das Überlauf-Menü der Werkzeugleiste stehen im nativen Fenster. Die
  Umwandlung einer Eingabemethode (IME) erscheint an der Schreibmarke des
  Fensters, das den Fokus hat.
- **Popups über den Rand:** ein Kontextmenü (samt Untermenüs), ein
  Leistenmenü, eine Klappliste, die Vorschläge eines Felds, ein
  aufgeklappter Monat oder das Rechtschreib-Menü, das über den Rand seines
  nativen Fensters ragt, bekommt ein eigenes randloses Fenster ohne Fokus
  und ohne Eintrag in der Taskleiste -- ausweichen muss es erst am Rand des
  Schirms. Klicks darin wirken wie im nativen Fenster. Unter Wayland (der
  Compositor bestimmt die Lage) und mit `DHRT_NO_POPUP_WINDOWS=1` weicht
  es stattdessen am Rand seines nativen Fensters aus. `GUI_POPUP_WINDOWS()`
  zählt die offenen Popup-Fenster. Im Hauptfenster bleibt es, wie es war:
  Popups weichen an seinem Rand aus.
- **Pixeldichte:** steht das native Fenster auf einem Schirm mit anderer
  Skalierung als das Hauptfenster (100 % neben 150 %), wird es dort
  entsprechend größer gezeichnet -- Linien glatt, Schrift in voller Größe
  gesetzt statt vergrößert. Zieht man es hinüber, passt es sich an.
  `GUI_WINDOW_NATIVE_SCALE(win)` nennt den Faktor (1.0 bei gleicher
  Dichte); alle Maße nach außen bleiben in Punkten der gui.
  `DHRT_NATIVE_SCALE=1.5` setzt ihn fest (Prüfungen ohne zweiten Schirm).
- **Bildschirmleser:** jedes echte Fenster hat seinen eigenen Baum für
  Hilfsprogramme (Windows UI Automation; macOS und Linux über AccessKit wie
  das Hauptfenster). Ein Leser findet die Widgets im Fenster, in dem sie
  stehen, und kann sie dort bedienen -- auch die einer abgerissenen
  Dock-Leiste.
- **Aufnahmen** (`AUTOMATION_RECORD`/`AUTOMATION_PLAY`) nehmen die echten
  Fenster mit: Zeilen `n Bild Fläche Art a b` gehen an das native Fenster
  dieser Nummer (1 = das erste angelegte). Arten: 0 Maus (x, y), 1/2
  Maustaste a runter/hoch, 3/4/5 Taste a (GLFW-Code) runter/hoch/wiederholt,
  6 Zeichen a, 7 Fokus a (0/1), 8 Rad (a, b), 9 Zeiger drinnen a (0/1).
  Von Hand geschrieben braucht ein Klick ohne vorherige Bewegung im Fenster
  ein `9` davor oder nur den Druck -- der Druck hält den Zeiger.
- Beispiel: [`examples/219_echte_fenster.dh`](../examples/219_echte_fenster.dh)
  (Palette, modaler Dialog, abreißbare Leisten).
- Während eines modalen Dialogs gelten nur **seine** Menüs (Kontextmenü,
  Menüleiste) -- die der Fenster dahinter bleiben gesperrt. Bis 2026.47
  waren alle gesperrt, auch die im Dialog selbst.

## Button

```basic
GUI_BUTTON(win, text$, x, y, w, h) -> GUI_WIDGET
```

`GUI_CLICKED(btn)` liefert in genau dem Frame **TRUE**, in dem die Maus über
dem Knopf **losgelassen** wurde (nachdem sie vorher darauf gedrückt wurde —
press-and-release über demselben Knopf, wie ein klassischer OK-Knopf).

Die Beschriftung steht mittig; `GUI_SET_ALIGN(btn, "links")` oder `"rechts"`
verschiebt sie (mit Sinnbild bleibt dessen Platz links stehen).

### Standard- und Abbrechen-Knopf

```basic
GUI_WINDOW_DEFAULT(win, okKnopf)      ' Enter im Fenster drückt ihn
GUI_WINDOW_CANCEL(win, abbruchKnopf)  ' ESC drückt ihn
```

Was jedes Formular braucht und was sonst jedes Programm mit `KEYHIT`
nachbaute, ohne den Fokus zu beachten. Der Standard-Knopf trägt den Akzent
als Rahmen, damit man sieht, was Enter tun wird. Die Taste gehört aber zuerst
dem Widget mit Fokus: ein Knopf mit Fokus nimmt Enter selbst,
ein Textbereich macht daraus einen Umbruch, eine Tabellenzelle in
Bearbeitung ihr Ende. **Aus einem Textfeld heraus** ist Enter dagegen genau
das: das Formular abschicken — das Feld meldet `GUI_ENTERED` **und** der
Standard-Knopf klickt. Ebenso aus einem Zahlenfeld (es übernimmt das
Getippte vorher) und aus einem Kästchen, Schalter oder Optionsfeld -- die
schalten mit der Leertaste, wie unter Windows, macOS und im Web. ESC greift nicht, solange eine Klappliste offen ist.
Beide werden in die `.dhform` geschrieben (`default_button`/`cancel_button`,
als Widget-Index).

## Label

```basic
GUI_LABEL(win, text$, x, y[, farbe]) -> GUI_WIDGET
```

Statischer Text. Default-Farbe weiß. Mit `GUI_SET_TEXT(lbl, ...)` jederzeit
änderbar (z. B. um einen Slider-Wert live anzuzeigen). Die Breite folgt dem
Text (gemessen in `GUI_UPDATE`, auch mit Schrift und Größe aus der
Stildatei), bis `GUI_SET_BOUNDS` oder `GUI_SET_WRAP` eine festlegt -- erst
dann wirkt `GUI_SET_ALIGN`. Im gespiegelten Fenster (`GUI_WINDOW_RTL`) endet
der Text so genau am Rand.

```basic
GUI_SET_WRAP(lbl, 220)              ' bei 220 px an Wortgrenzen umbrechen
GUI_SET_ALIGN(lbl, "rechts")        ' innerhalb der Widget-Breite
```

**Umbruch:** `GUI_SET_WRAP(lbl, breite)` setzt die Breite und lässt den Text
an Wortgrenzen umbrechen; ein Wort, das allein nicht in die Zeile passt, wird
an der Zeichengrenze geteilt, `\n` bleibt ein Umbruch. Die **Höhe folgt dem
Text** — `GUI_GET_H(lbl)` liefert sie ab dem nächsten `GUI_UPDATE`, denn
gemessen wird mit der Schrift des Widgets, und die kennt nur die Laufzeit.
`0` schaltet den Umbruch ab. **Ausrichtung:** `GUI_SET_ALIGN` gilt je Zeile
innerhalb der Widget-Breite; ohne Umbruch ist die Breite die geschätzte
Textbreite, also vorher `GUI_SET_BOUNDS` geben.

## Checkbox

```basic
GUI_CHECKBOX(win, label$, x, y[, default]) -> GUI_WIDGET
```

Klick toggelt. `GUI_CHECKED(chk)` liefert den Zustand, `GUI_SET_CHECKED` setzt
ihn programmatisch.

## Slider

```basic
GUI_SLIDER(win, x, y, w, min, max[, default]) -> GUI_WIDGET
```

Horizontaler Wert-Schieber. `GUI_VALUE(s)` liefert den FLOAT-Wert,
`GUI_SET_VALUE(s, v)` setzt ihn (geclamped auf `[min, max]`). `max > min` ist
Pflicht.

## TextInput

```basic
GUI_TEXTINPUT(win, x, y, w, h[, platzhalter$]) -> GUI_WIDGET
```

Einzeiliges Eingabefeld. Klick fokussiert, getippte Zeichen werden angehängt,
Backspace löscht. `GUI_TEXT(tf)` liefert den Inhalt, `GUI_SET_TEXT(tf, ...)`
belegt ihn vor. Ein blinkender Cursor erscheint am fokussierten Feld.
**Strg+Z / Strg+Y** nehmen beim Tippen zurück und holen wieder — Anschläge
innerhalb von 0,8 s sind ein Schritt, sonst nähme Strg+Z ein Zeichen statt
eines Wortes zurück. Ein `GUI_SET_TEXT` leert den Verlauf: was das Programm
setzt, ist kein Schritt des Nutzers.

```basic
GUI_TEXTINPUT_SET(tf, "passwort", 1)     ' Punkte statt Zeichen; GUI_TEXT liefert den echten Text
GUI_TEXTINPUT_SET(tf, "nur_lesen", 1)    ' anzeigen, markieren, kopieren -- aber nicht ändern
GUI_TEXTINPUT_SET(tf, "maxlaenge", 8)    ' schneidet ab, auch beim Einfügen (0 = frei)
GUI_TEXTINPUT_SET(tf, "zahlen", 2)       ' 1 = ganze Zahl (mit Vorzeichen), 2 = Kommazahl (Punkt oder Komma),
                                         ' 3 = Geldbetrag: "48,00" im Feld, 4800 (Cent) in der Bindung
GUI_SET_ALIGN(tf, "rechts")              ' Zahlen stehen rechts -- solange der Text hineinpasst
```

Der Zahlenfilter lehnt eine Eingabe als Ganzes ab, die das Feld ungültig
machte, lässt aber Zwischenstände wie `-` durch — sonst ließe sich eine
negative Zahl gar nicht tippen. **Enter** meldet das Feld über
`GUI_ENTERED(tf)` (genau ein Bild lang, wie `GUI_CLICKED`) oder den Rückruf
`GUI_ON_ENTER(tf, handler)`; hat das Fenster einen Standard-Knopf, klickt der
im selben Bild (siehe [Button](#button)).


### Suchfeld, Sinnbilder, Vorschläge

```basic
IMPORT "gui"
SCREEN(500, 300, "Suche", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Suche", 0, 0, 500, 300)
DIM such AS GUI_WIDGET : such = GUI_TEXTINPUT(w, 10, 10, 260, 28, "Suchen ...")
GUI_TEXTINPUT_SET(such, "suche", 1)        ' Lupe links, Kreuz rechts, Meldung nach einer Pause
DIM land AS GUI_WIDGET : land = GUI_TEXTINPUT(w, 10, 50, 260, 28, "Land")
GUI_TEXTINPUT_COMPLETION(land, ["Deutschland", "Dänemark", "Österreich", "Schweiz"])
DIM pw AS GUI_WIDGET : pw = GUI_TEXTINPUT(w, 10, 90, 260, 28, "Kennwort")
GUI_TEXTINPUT_SET(pw, "passwort", 1)
GUI_TEXTINPUT_ICON(pw, "", "auge")         ' ein Sinnbild rechts im Feld
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_SEARCH_CHANGED(such) THEN PRINT "suchen nach " + GUI_TEXT(such)
    IF GUI_COMPLETION_CHOSEN(land) >= 0 THEN PRINT "gewählt: " + GUI_TEXT(land)
    IF GUI_ICON_CLICKED(pw) = 2 THEN GUI_TEXTINPUT_SET(pw, "passwort", 0)
    CLS(0)
    GUI_DRAW()
    FLIP()
WEND
```

Ein **Suchfeld** meldet seinen Text erst, wenn 150 ms lang nichts getippt
wurde -- sonst liefe eine Suche über tausend Einträge bei jedem Buchstaben.
Enter, das Kreuz und ESC melden sofort; das Kreuz und ESC leeren das Feld.
ESC in einem leeren Suchfeld gehört wieder dem Abbrechen-Knopf des Fensters.
`GUI_TEXT` und `on_change` folgen weiter jedem Anschlag.

**Sinnbilder** (`GUI_TEXTINPUT_ICON`, dieselben Namen wie bei Knöpfen und
Menüs) nehmen links bzw. rechts Platz; der Text beginnt dahinter, und ein
Klick auf ein Sinnbild setzt keine Schreibmarke, sondern meldet sich über
`GUI_ICON_CLICKED` (und gibt dem Feld den Fokus).

**Vorschläge** erscheinen beim Tippen unter dem Feld (über dem Feld, wenn
unten kein Platz ist): was mit dem Getippten anfängt zuerst, dann was es
irgendwo enthält, Groß/klein egal; der passende Teil steht in der
Akzentfarbe. Pfeile wählen, Enter oder ein Klick übernimmt, ESC schließt die
Liste. Solange ein Vorschlag markiert ist, gehört Enter der Liste, nicht dem
Standard-Knopf. Höchstens acht Zeilen stehen auf einmal da. In der `.dhform`
stehen `suche`, `icons` und `vorschlaege`.

## Panel

```basic
GUI_PANEL(win, x, y, w, h[, titel$]) -> GUI_WIDGET
```

Rein dekorativer Container (Rahmen + optionale Titelzeile). Nicht interaktiv.

## Formular-Widgets: Radio, Dropdown, ProgressBar

### RadioButton (Gruppen, gegenseitiger Ausschluss)

```basic
DIM easy AS GUI_WIDGET
easy = GUI_RADIO(win, "diff", "Einfach", 20, 60)   ' Gruppe "diff"
DIM hard AS GUI_WIDGET
hard = GUI_RADIO(win, "diff", "Schwer", 20, 90)    ' selbe Gruppe
GUI_SET_CHECKED(easy, TRUE)                          ' waehlt easy, deselektiert die Gruppe
```

Radios mit derselben `group$` im selben Fenster schliessen sich gegenseitig aus.
- `GUI_CHECKED(radio)` → ist dieser gewählt?
- `GUI_RADIO_SELECTED(radio)` → Index (0-basiert, Erstellungsreihenfolge) des
  gewählten Radios der Gruppe, oder `-1`. (`radio` darf ein beliebiges der Gruppe sein.)
- `GUI_ON_CHANGE(radio, handler)` feuert bei Auswahl.

### Dropdown / ComboBox

```basic
DIM farben[3] AS STRING
farben[0]="Rot" : farben[1]="Grün" : farben[2]="Blau"
DIM dd AS GUI_WIDGET
dd = GUI_DROPDOWN(win, 20, 130, 160, 24, farben)   ' Klick klappt die Liste auf
```

- `GUI_DROPDOWN_SELECTED(dd)` → Index (oder `-1`), `GUI_DROPDOWN_TEXT(dd)` → gewählter Text.
- `GUI_DROPDOWN_SET_SELECTED(dd, i)` setzt die Auswahl, `GUI_SET_DROPDOWN(dd, items)` ersetzt die Liste.
- `GUI_SET_TEXT(dd, "kg")` wählt den Eintrag, der so heißt (Groß/klein egal), sonst keinen; `GUI_TEXT(dd)` liefert den Text der Auswahl wie `GUI_DROPDOWN_TEXT` (bearbeitbar: siehe unten).
- `GUI_ON_CHANGE(dd, handler)` feuert bei Auswahländerung. Das aufgeklappte Popup
  wird über allen anderen Widgets gezeichnet; Klick daneben schliesst es.
- **Lange Listen**: das Popup zeigt höchstens zehn Einträge auf einmal, der Rest
  rollt (Mausrad über dem Popup, Rollbalken rechts, Klick in den Balken rollt
  dorthin). Beim Öffnen steht die Auswahl in der Mitte. Ist unter der Box kein
  Platz, aber darüber, klappt die Liste **nach oben** auf.
- **Tastatur**: zu öffnen Leertaste, Enter oder Pfeil ab. Offen bewegen Pfeile,
  Bild auf/ab, Pos1/Ende und Tippen nur eine **Markierung**; Enter oder
  Leertaste übernimmt sie, **ESC schließt ohne Änderung**. So feuert Blättern
  kein `on_change`, und ein Irrtum lässt sich zurücknehmen.
- **Tippen springt** wie in der Liste: bei geschlossener Klappliste wählt es
  gleich den nächsten passenden Eintrag, bei offener markiert es ihn.
- **Platzhalter**: `GUI_DROPDOWN_PLACEHOLDER(dd, "Bitte wählen")` steht gedämpft
  in der Box, solange nichts gewählt ist (`GUI_DROPDOWN_SET_SELECTED(dd, -1)`);
  er steht in der `.dhform` (`placeholder`).
- **Bearbeitbar** (Combobox): `GUI_DROPDOWN_SET(dd, "bearbeitbar", 1)` macht
  aus der Box ein Textfeld mit Pfeil. Getippt wird wie in einem Textfeld
  (Markieren, Strg+Z, Einfügen); die Liste **schlägt vor** -- sie klappt auf
  und markiert den ersten Eintrag, der so anfängt. **Übernommen wird der
  Vorschlag nur mit den Pfeilen**: Enter nimmt den mit Pfeil ab/auf gewählten
  Eintrag, sonst bleibt, was getippt ist (ein Vorschlag, der von selbst
  gewönne, ersetzte „Rotwein“ durch „Rot“). Ein Klick ins Feld setzt die
  Schreibmarke, nur der Pfeil klappt auf; Pfeil ab öffnet, ESC klappt zu.
  `GUI_DROPDOWN_TEXT` und `GUI_TEXT` liefern den **Text**, `GUI_DROPDOWN_SELECTED`
  den Eintrag, der genau so heißt (Groß/klein egal) -- sonst `-1`.
  `GUI_SET_TEXT` setzt den Text, `GUI_DROPDOWN_SET_SELECTED` schreibt den
  Eintrag ins Feld. Enter aus dem Feld schickt das Formular ab wie aus einem
  Textfeld (`GUI_ENTERED`, Standard-Knopf). In der `.dhform` steht
  `bearbeitbar`.

```basic
DIM stadt AS GUI_WIDGET
stadt = GUI_DROPDOWN(win, 20, 20, 220, 28, ["Berlin", "Bremen", "Hamburg", "München"])
GUI_DROPDOWN_SET(stadt, "bearbeitbar", 1)
' ... nach GUI_UPDATE:
IF GUI_ENTERED(stadt) THEN PRINT GUI_DROPDOWN_TEXT(stadt); GUI_DROPDOWN_SELECTED(stadt)
```

### ProgressBar

```basic
DIM bar AS GUI_WIDGET
bar = GUI_PROGRESS(win, 20, 170, 200, 18)
GUI_SET_VALUE(bar, 0.65)        ' 0.0 .. 1.0 (zeigt "65%")
PRINT GUI_VALUE(bar)
```

Nicht interaktiv; Fortschritt via `GUI_SET_VALUE` (0..1, geklemmt).

### Spinner — Zahlenfeld mit +/-

```basic
DIM sp AS GUI_WIDGET
sp = GUI_SPINNER(win, 20, 200, 120, 0, 100, 50, 5)   ' min 0, max 100, Start 50, Schritt 5
GUI_ON_CHANGE(sp, wert_geaendert)                     ' FUNCREF = der nackte Name
PRINT GUI_VALUE(sp)                                   ' aktueller Wert (FLOAT)
```

Eingabefeld mit zwei Schaltflächen (▲/▼) rechts. Der Wert ändert sich um `step`
(Default 1) per Klick auf die Buttons, **Mausrad** über dem Feld oder **Pfeil
hoch/runter**, wenn das Feld den Fokus hat (Klick hinein). Immer auf `[min, max]`
geklemmt. `GUI_VALUE`/`GUI_SET_VALUE` lesen/setzen den Wert, `GUI_ON_CHANGE`
feuert bei jeder Änderung. Ganze Zahlen werden ohne Nachkommastellen angezeigt.

### Splitter — verschiebbare Trennlinie

```basic
DIM spl AS GUI_WIDGET
spl = GUI_SPLITTER(win, 300, 70, 360, "v", 140, 440)   ' senkrechter Balken, x 140..440
' ... jeden Frame: Position lesen und zwei Bereiche layouten:
DIM sx AS INTEGER : sx = GUI_VALUE(spl)
GUI_SET_BOUNDS(linksPanel,  20,   70, sx - 20,        360)
GUI_SET_BOUNDS(rechtsPanel, sx+6, 70, 580 - (sx+6),   360)
```

Ein dünner Greif-Balken, den man mit der Maus zieht. `orient$` = `"v"`/`"vertical"`
(senkrechter Balken, zieht waagerecht) oder `"h"`/`"horizontal"` (waagerechter
Balken, zieht senkrecht). Bei `"v"` ist `x` die Startposition (geklemmt auf
`[min, max]`) und der Balken läuft von `y` über `length` Pixel; bei `"h"` sind
`x`/`y` getauscht. Das GUI hat **kein** Layout-Parenting — die Trennlinie liefert
nur ihre Position (`GUI_VALUE`, fenster-relativ); damit legst du selbst die zwei
Bereiche per `GUI_SET_BOUNDS` fest. `GUI_ON_CHANGE` feuert beim Ziehen.

### Icon-Buttons & Toolbar

```basic
DIM tb AS GUI_WIDGET : tb = GUI_TOOLBAR(win, 0, 0, 600, 46)        ' Streifen
DIM icSave AS INTEGER : icSave = GENTEX_COLOR(28, 28, &H4BE87A)    ' Icon = Textur-Handle
DIM bSave AS GUI_WIDGET : bSave = GUI_ICON_BUTTON(win, 8, 7, 34, 32, icSave)        ' nur Icon
DIM bRun  AS GUI_WIDGET : bRun  = GUI_ICON_BUTTON(win, 120, 7, 110, 32, icSave, "Start")  ' Icon + Text
IF GUI_CLICKED(bSave) THEN ...
GUI_SET_ICON(bRun, icOther)                                        ' Icon wechseln
```

`GUI_ICON_BUTTON` ist ein **ganz normaler Button** (`GUI_CLICKED`/`GUI_ON_CLICK`)
mit einem Bild. `tex` ist ein Textur-Handle aus `LOADIMAGE` oder `GENTEX_*` —
oder der **Name eines eingebauten Sinnbilds** (siehe unten).
**Ohne** Text wird der Button flach gezeichnet (Fläche nur bei Hover/Klick) und
das Icon mittig — der klassische Toolbar-Look; **mit** Text steht das Icon links,
der Text rechts (normale Button-Optik).

### Werkzeugleiste mit Einträgen

```basic
DIM tb AS GUI_WIDGET : tb = GUI_TOOLBAR(win, 0, 0, 800, 36)
GUI_TOOLBAR_ADD(tb, "neu", "Neue Datei (Strg+N)")         ' 0
GUI_TOOLBAR_ADD(tb, "sichern", "Sichern (Strg+S)")        ' 1
GUI_TOOLBAR_SEPARATOR(tb)                                 ' 2
GUI_TOOLBAR_ADD(tb, "start", "Starten (F5)")              ' 3
GUI_TOOLBAR_ADD(tb, "umbruch", "Zeilenumbruch")           ' 4
GUI_TOOLBAR_CHECKABLE(tb, 4, TRUE)
GUI_TOOLBAR_SPACER(tb)                                    ' 5 -- schiebt den Rest nach rechts
GUI_TOOLBAR_ADD(tb, "einstellungen", "Einstellungen")     ' 6

' je Bild, nach GUI_UPDATE:
SELECT CASE GUI_TOOLBAR_CLICKED(tb)
    CASE 0 : PRINT "neue Datei"
    CASE 3 : PRINT "starten"
    CASE 4 : PRINT "Umbruch "; GUI_TOOLBAR_CHECKED(tb, 4)
END SELECT
```

Bis Stand 25 war `GUI_TOOLBAR` nur ein Streifen, auf den ein Programm
Icon-Knöpfe legte und bei jeder Größenänderung von Hand verschob — mit
Bildern, die für eine Größe gemalt waren und für die Leiste gestreckt
wurden. Jetzt **verteilt die Leiste ihre Einträge selbst**: Knöpfe sind so
breit wie die Leiste hoch (minus 6 Punkte), Trenner 11, eine Lücke nimmt
den übrigen Platz. Die Nummer eines Eintrags ist die Reihenfolge des
Anlegens, Trenner und Lücken zählen mit.

**Eingebaute Sinnbilder** werden in der Größe gezeichnet, in der sie
gebraucht werden — als Striche auf einem 16er-Raster, nicht als gestrecktes
Pixelbild —, alle mit derselben Strichstärke und in der Textfarbe des
Themas. Starten, Stoppen, Prüfen und Haltepunkt tragen ihre eigene Farbe.
Dieselben Namen nehmen `GUI_ICON_BUTTON`, `GUI_SET_ICON` und
`GUI_MENU_ICON`, damit Menü und Leiste gleich aussehen:

`neu`, `datei`, `oeffnen`, `sichern`, `drucken`, `export`, `import`,
`rueckgaengig`, `wiederholen`, `ausschneiden`, `kopieren`, `einfuegen`,
`suchen`, `start`, `stopp`, `pause`, `debug`, `haltepunkt`, `pruefen`,
`profil`, `handbuch`, `einstellungen`, `werkzeug`, `umbruch`, `info`,
`warnung`, `plus`, `minus`, `schliessen`, `links`, `rechts`, `hoch`,
`runter`, `menue`, `aktualisieren`, und für Malwerkzeuge und Editoren
`stift`, `radierer`, `fuellen`, `linie`, `rechteck`, `ellipse`, `pipette`,
`auswahl`, `lasso`, `zauberstab`, `verschieben`, `spruehen`, `wuerfel`,
`raster`, `auge`, `auge_zu`, `spiegeln`, `drehen`, und für Dateiarten in
Bäumen `ordner`, `ordner_offen`, `datei_code`, `datei_test`, `datei_bild`,
`datei_daten`, `datei_text`, `datei_ton`, `datei_form`.

Ein unbekannter Name ist ein **Fehler**, der die bekannten aufzählt — ein
still leerer Knopf fiele erst auf, wenn jemand ihn sucht. Wer ein eigenes
Bild will, gibt statt des Namens ein Textur-Handle.

Ein Knopf zeigt seine Fläche nur, wenn er etwas zu sagen hat: unter der
Maus, gedrückt oder eingeschaltet (ein Hauch Akzent, damit zwei
eingeschaltete nebeneinander noch wie Knöpfe aussehen). Ein Klick zählt,
wenn die Taste auf **demselben** Knopf wieder hochgeht; wegziehen nimmt den
Druck zurück. `GUI_TOOLBAR_CLICKED` meldet ihn genau ein Bild lang,
`GUI_CLICKED(tb)` und `GUI_ON_CLICK` feuern ebenfalls. Trenner, Lücken und
gesperrte Knöpfe nehmen keinen Klick an. Jeder Eintrag hat seinen eigenen
Tooltip, und ein Bildschirmleser sieht die Knöpfe als Knöpfe.

**Ohne Einträge bleibt die Leiste der Streifen, der sie war**, und nimmt
keine Klicks an — Knöpfe, die ein älteres Programm darauf legt, treffen
weiter. In der `.dhform` stehen die Einträge unter `leiste` (Bilder nicht —
Textur-Handles gelten nur in diesem Lauf).

**Passt nicht alles hinein**, wandern die hinteren Knöpfe in ein **»-Menü**
am rechten Ende: so viele wie neben den »-Knopf passen, bleiben stehen,
Lücken fallen weg, und ein Trenner an der Bruchstelle verschwindet. Ein Klick
auf einen Eintrag im Menü ist derselbe Klick wie auf den Knopf
(`GUI_TOOLBAR_CLICKED`), gesperrte stehen gedämpft da, eingeschaltete in der
Akzentfarbe. `GUI_TOOLBAR_OVERFLOW` sagt, wie viele gerade im Menü stehen.

### Statusleiste und Pfadleiste

```basic
DIM sb AS GUI_WIDGET : sb = GUI_STATUSBAR(win, 0, 560, 800, 24, "Bereit.")
DIM fPos AS INTEGER : fPos = GUI_STATUSBAR_ADD(sb, "Zeile 1", 140, "mitte")
GUI_STATUSBAR_CLICKABLE(sb, fPos, TRUE)
GUI_STATUSBAR_TIP(sb, fPos, "Gehe zu Zeile")

DIM pf AS GUI_WIDGET : pf = GUI_BREADCRUMB(win, 0, 0, 800, 22)
GUI_BREADCRUMB_ADD(pf, "spiel.dh", "1")
GUI_BREADCRUMB_ADD(pf, "class Held", "12")

' je Bild:
GUI_SET_TEXT(sb, "Gesichert.")                     ' Feld 0
IF GUI_STATUSBAR_CLICKED(sb) = fPos THEN PRINT "Gehe zu Zeile"
IF GUI_BREADCRUMB_CLICKED(pf) >= 0 THEN PRINT GUI_BREADCRUMB_DATA$(pf, GUI_BREADCRUMB_CLICKED(pf))
```

Eine **Statusleiste** hat Felder: feste Breiten zuerst, der Rest geht an die
Felder mit Breite 0. Bis dahin schrieb ein Programm alles in eine
Beschriftung — und die Stelle der Schreibmarke überschrieb bei jedem Pfeil
die letzte Meldung. `GUI_SET_TEXT` und `GUI_TEXT` meinen das erste Feld, eine
Beschriftung als Statuszeile lässt sich also ohne Umschreiben ersetzen.
Klickbare Felder heben sich unter der Maus ab und melden sich über
`GUI_STATUSBAR_CLICKED`; ein Bildschirmleser hört die Felder als Status und
die klickbaren als Knöpfe.

Eine **Pfadleiste** zeigt Teile mit einem Winkel dazwischen; der letzte ist
„wo man steht“ und steht kräftiger da. Jeder Teil trägt einen unsichtbaren
Wert (einen Pfad, eine Zeilennummer). **Passt nicht alles hinein, fallen die
vorderen Teile unter ein „…“** — das Ende eines Pfades ist das, was man
braucht; der Tooltip über dem „…“ nennt den ganzen Pfad, und ein
Bildschirmleser bekommt ihn ohnehin vollständig. Die Breiten werden in
`GUI_UPDATE` gemessen, der Klick liest dieselbe Zahl.

Beide stehen in der `.dhform` (`status` mit Feldern, `pfad` mit Teilen und
Werten).

## ListBox, Image, Canvas

### ListBox — scrollbare Auswahlliste

```basic
DIM obst[3] AS STRING
obst[0]="Apfel" : obst[1]="Birne" : obst[2]="Kirsche"
DIM lb AS GUI_WIDGET
lb = GUI_LISTBOX(win, 20, 40, 160, 100, obst)   ' Klick wählt, Mausrad scrollt
```

- `GUI_LISTBOX_SELECTED(lb)` → Index (oder `-1`), `GUI_LISTBOX_TEXT(lb)` → Text.
- `GUI_LISTBOX_SET_SELECTED(lb, i)`, `GUI_SET_LISTBOX(lb, items)`.
- `GUI_ON_CHANGE(lb, handler)` feuert bei Auswahl. (Teilt die Item-Logik mit
  Dropdown — die `GUI_DROPDOWN_*`-Getter funktionieren auch auf ListBoxen.)

**Einträge einzeln** (seit 2026-09-04, auch für Klapplisten): `GUI_LISTBOX_ADD(lb, text$[, pos])`
liefert den Index, `GUI_LISTBOX_REMOVE`, `GUI_LISTBOX_CLEAR`, `GUI_LISTBOX_COUNT`,
`GUI_LISTBOX_ITEM`, `GUI_LISTBOX_SET_ITEM`, `GUI_LISTBOX_MOVE(lb, von, nach)`
(herausnehmen und einsetzen, nicht tauschen). Die Auswahl **meint weiter denselben
Eintrag**: wird davor eingefügt oder gelöscht, rückt sie mit; wird der gewählte
Eintrag gelöscht, ist nichts mehr gewählt. Vorher ließ sich die Liste nur als Ganzes
ersetzen, und `GUI_SET_LISTBOX` setzt den Rollstand zurück.

```basic
GUI_LISTBOX_SET(lb, "kaestchen", 1)          ' ein Haken je Eintrag; Klick aufs Kaestchen kippt NUR den Haken
GUI_LISTBOX_SET(lb, "mehrfachauswahl", 1)    ' Strg+Klick sammelt, Umschalt+Klick spannt vom Anker
GUI_LISTBOX_ICON(lb, 0, bild)                ' Sinnbild links vom Text
GUI_LISTBOX_COLOR(lb, 2, RED)                ' Textfarbe eines Eintrags
IF GUI_DOUBLE_CLICKED(lb) THEN oeffnen(GUI_LISTBOX_SELECTED(lb))
```

Mit **Kästchen** kippt ein Klick auf das Kästchen nur den Haken (die Auswahl bleibt,
sonst wählte man beim Abhaken jedes Mal um), die Leertaste den Haken der gewählten
Zeile; beides feuert `on_change`. Die **Mehrfachauswahl** hat dieselben Abfragen wie
die Tabelle: `GUI_LISTBOX_IS_SELECTED`, `GUI_LISTBOX_SELECT`, `GUI_LISTBOX_SEL_COUNT`,
`GUI_LISTBOX_SEL_ROW(lb, k)` (der k-te gewählte, in Listenreihenfolge),
`GUI_LISTBOX_CLEAR_SELECTION`; `GUI_LISTBOX_SELECTED` bleibt die zuletzt angeklickte
Zeile, ein Pfeil setzt die Menge auf eine Zeile. Ohne Mehrfachauswahl liefern die
Abfragen die eine gewählte Zeile. `GUI_DOUBLE_CLICKED(lb)` gilt ein Bild lang wie
`GUI_CLICKED`. Haken, Farben, Auswahl und die beiden Schalter stehen in der `.dhform`
(`list`), Sinnbilder als Textur-Handles nicht.

### Listen komfortabel

```basic
DIM lb AS GUI_WIDGET
lb = GUI_LISTBOX(win, 20, 40, 260, 220, ["Obst", "Apfel", "Birne", "Gemüse", "Mais"])
GUI_LISTBOX_HEADER(lb, 0, TRUE)                ' Gruppenköpfe
GUI_LISTBOX_HEADER(lb, 3, TRUE)
GUI_LISTBOX_SET_DATA(lb, 1, "artikel-17")      ' unsichtbar: die ID der Datenbankzeile
GUI_LISTBOX_DETAIL(lb, 1, "1,20 €")            ' Zusatztext rechts
GUI_LISTBOX_TIP(lb, 1, "aus der Region")
GUI_LISTBOX_ENABLE(lb, 2, FALSE)               ' ausverkauft: sichtbar, nicht wählbar
GUI_LISTBOX_PLACEHOLDER(lb, "Keine Treffer")
GUI_LISTBOX_SORT(lb)                           ' natürlich, innerhalb der Gruppen

GUI_LISTBOX_FILTER(lb, "ap")                   ' etwa je Bild aus einem Suchfeld
IF GUI_DOUBLE_CLICKED(lb) THEN PRINT GUI_LISTBOX_DATA$(lb, GUI_LISTBOX_SELECTED(lb))
```

Was eine Liste im Alltag braucht, kann sie seit Stand 27 selbst:

* **Ein unsichtbarer Wert je Eintrag** (`SET_DATA`/`DATA$`/`FIND_DATA`). Der
  Text ist für Menschen und ändert sich; eine gemerkte Nummer stimmt nach
  dem ersten Einfügen nicht mehr. Der Wert reist mit, wenn der Eintrag
  verschoben, einsortiert oder davor etwas eingefügt wird.
* **Zusatztext rechts** (`DETAIL`), gedämpft und rechtsbündig; der Haupttext
  endet vor ihm, statt darunter weiterzulaufen.
* **Gesperrte Einträge** und **Gruppenköpfe** sind sichtbar, aber weder
  anklickbar noch mit den Pfeilen erreichbar — ein Pfeil springt über sie
  hinweg. Wird ein gewählter Eintrag gesperrt, fällt die Wahl weg.
* **Filter**: nur, was den Teiltext im Text oder Zusatztext enthält, ohne
  Rücksicht auf Groß/klein. Ein Gruppenkopf bleibt stehen, solange in seiner
  Gruppe etwas passt. **Die Einträge bleiben, wo sie sind**: alle Nummern
  nach außen sind weiter Eintragsnummern, die sichtbare Reihenfolge liefern
  `VIEW_COUNT`/`VIEW_ROW` (wie bei der Tabelle). Ist nichts zu sehen, steht
  der Hinweis aus `PLACEHOLDER` da statt einer leeren Fläche.
* **Sortieren** ist natürlich — „Datei 9“ vor „Datei 10“, Groß/klein egal —
  und bleibt innerhalb der Gruppen; sonst risse es die Köpfe von ihren
  Einträgen. Die Auswahl meint danach denselben Eintrag.
* **Tastatur**: Bild auf/ab blättern, **Enter** meldet `GUI_DOUBLE_CLICKED`
  (öffnen ohne Maus), und **Tippen springt**: Buchstaben wählen den nächsten
  Eintrag, der so anfängt; was innerhalb einer Sekunde getippt wird, ist ein
  Wort („ki“ → „Kirsche“), dieselbe Taste mehrmals läuft durch alle mit
  diesem Anfang.
* **Suchen** (`FIND`) und **hinrollen** (`SCROLL_TO`) vom Programm aus.
* **Rollbalken**: passen nicht alle Einträge hinein, steht rechts ein Balken.
  Den Griff zieht man, ein Klick in die Rinne setzt ihn unter die Maus (und
  man kann gleich weiterziehen). Die Zeilen enden vor dem Balken.
* **Weiches Rollen**: das Mausrad rollt über die Dauer der Übergänge
  (`uebergang`, siehe [Übergänge](#übergänge)) statt zu springen; mehrere
  Radschritte hintereinander addieren sich. Rollt etwas anderes (Pfeiltaste,
  `SCROLL_TO`), gibt das Rad nach.
* **Rechtsklick wählt**: ein Kontextmenü bezieht sich auf die Zeile, auf die
  man zeigt. In einer Mehrfachauswahl bleibt die Auswahl stehen, wenn die
  Zeile dazugehört — so wirkt „Löschen“ auf alle gewählten.
* **Umbenennen** mit `GUI_LISTBOX_SET(lb, "bearbeitbar", 1)`: **F2** öffnet
  über dem gewählten Eintrag ein Eingabefeld, der Text ist markiert. Enter
  oder ein Klick daneben übernimmt, ESC nimmt zurück; Tab oder ein anderer
  Fokus übernimmt ebenfalls. Markieren, Strg+A/C/V/X gehen wie im Textfeld.
  `GUI_LISTBOX_EDIT(lb, i)` beginnt es vom Programm aus (etwa aus einem
  Kontextmenü „Umbenennen“ — das geht auch ohne den Schalter),
  `GUI_LISTBOX_EDITED(lb)` meldet ein Bild lang, welcher Eintrag einen neuen
  Namen hat (ein unveränderter Text zählt nicht), `on_change` feuert.
  **ESC-Falle** wie bei der Tabelle: wer ESC selbst abfragt (etwa zum
  Beenden), prüft vorher `GUI_LISTBOX_EDITING(lb) < 0`.

Ein Bildschirmleser sieht nur die sichtbaren Einträge, gesperrte als
gesperrt, und den Zusatztext als Teil des Namens. Werte, Zusatztexte,
Tooltips, Köpfe, gesperrte Einträge und der Hinweis stehen in der
`.dhform`; der Filter nicht — er ist ein Blick, kein Inhalt.

### Image — Bild/Icon im UI

```basic
DIM logo AS INTEGER
logo = LOADIMAGE("assets/logo.png")
DIM iw AS GUI_WIDGET
iw = GUI_IMAGE(win, 20, 20, 96, 96, logo)   ' skaliert ins Rechteck
GUI_SET_IMAGE(iw, anderesBild)              ' Bild wechseln
```

Zeigt eine via `LOADIMAGE` geladene Textur, auf das Widget-Rechteck skaliert.

### Canvas — freie Zeichenfläche („Mini-Screen" im Fenster)

Ein Canvas reserviert einen Bereich, in den du mit den **normalen
Zeichenbefehlen** (`PLOT`/`LINE`/`BOX`/`CIRCLE`/`DRAWIMAGE`/3D …) malst — ideal
für ein eingebettetes Spiel, einen Diagramm- oder Vorschau-Bereich.

```basic
DIM cv AS GUI_WIDGET
cv = GUI_CANVAS(win, 10, 30, 280, 180)

' --- pro Frame ---
GUI_UPDATE()
GUI_DRAW()                       ' zeichnet das Fenster + den Canvas-Rahmen
' Danach in den Canvas-Bereich malen (absolute Bildschirm-Koordinaten):
DIM cx AS INTEGER : DIM cy AS INTEGER : DIM cw AS INTEGER : DIM ch AS INTEGER
cx = GUI_CANVAS_SCREEN_X(cv) : cy = GUI_CANVAS_SCREEN_Y(cv)
cw = GUI_CANVAS_SCREEN_W(cv) : ch = GUI_CANVAS_SCREEN_H(cv)
BOX(cx, cy, cx + cw, cy + ch, &H101820)
CIRCLE(cx + cw/2, cy + ch/2, 30, &H30FFA0)
FLIP()
```

`GUI_CANVAS_SCREEN_X/Y/W/H` liefern den **absoluten** Inhaltsbereich in Bildschirmpunkten, wie
ihn die Zeichenbefehle brauchen (folgt dem Fenster beim Verschieben); `GUI_CANVAS_X/Y/W/H`
nennen dieselbe Fläche logisch, wie alle Lagen der gui. Du zeichnest **nach** `GUI_DRAW`.

**Mit `GUI_CANVAS_BEGIN` und `GUI_CANVAS_END`** ist das Malen auf die Fläche
zugeschnitten -- und es landet dort, wo die Fläche steht: auch in einem
**echten Fenster** (`GUI_WINDOW_NATIVE`). Ohne die beiden gehen die
Zeichenbefehle immer ins Hauptfenster, eine Fläche im echten Fenster bliebe
leer. Menüs und Popups, die über der Fläche liegen, kommen dabei wieder
obenauf. `MOUSEX`/`MOUSEY` sprechen vom Hauptfenster; `GUI_CANVAS_MOUSE` sieht
den Zeiger durch das Fenster der Fläche, relativ zu ihr:

```basic
IMPORT "gui"
SCREEN(400, 300, "Malen", 1)
DIM win AS GUI_WINDOW : win = GUI_WINDOW("Malen", 20, 20, 300, 220)
DIM cv AS GUI_WIDGET : cv = GUI_CANVAS(win, 10, 10, 280, 180)
DIM nativ AS BOOLEAN : nativ = GUI_WINDOW_NATIVE(win, TRUE)
DIM x AS INTEGER
DIM y AS INTEGER
DIM unten AS BOOLEAN
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    (x, y, unten) = GUI_CANVAS_MOUSE(cv)
    CLS(0)
    GUI_DRAW()
    GUI_CANVAS_BEGIN(cv)
    BOX(GUI_CANVAS_SCREEN_X(cv), GUI_CANVAS_SCREEN_Y(cv), GUI_CANVAS_SCREEN_X(cv) + 280, GUI_CANVAS_SCREEN_Y(cv) + 180, &H101820)
    IF unten THEN CIRCLE(GUI_CANVAS_SCREEN_X(cv) + x, GUI_CANVAS_SCREEN_Y(cv) + y, 8, &H30FFA0)
    GUI_CANVAS_END()
    FLIP()
WEND
```

### Ein Fenster über dem Gezeichneten: `GUI_DRAW_WINDOW`

Daraus folgt ein Fallstrick, den man erst sieht, wenn man ihn hat: **ein
Fenster, das über einer Zeichenfläche liegt, verschwindet hinter deren
Inhalt.** `GUI_DRAW` zeichnet Fenster und Zeichenflächen in einem Durchgang,
und der Inhalt einer Zeichenfläche entsteht per Bauart danach. Ein Dialog, der
mitten auf der Fläche aufgeht, ist damit unsichtbar — er sperrt die Eingabe und
ist nicht zu sehen, das Programm wirkt eingefroren.

Ein zweites `GUI_DRAW` hilft nicht: es zeichnet auch die Fenster-Hintergründe
und die Zeichenflächen neu, also genau das, was gerade gemalt wurde. Stattdessen
das eine Fenster am Ende des Bildes noch einmal:

```basic
GUI_UPDATE()
GUI_DRAW()
' ... hier malt das Programm in seine Zeichenflächen ...
IF dialogOffen THEN GUI_DRAW_WINDOW(dlg)    ' obenauf, zuletzt
FLIP()
```

Ein unsichtbares oder zerstörtes Fenster zeichnet nichts (kein Fehler) — der
Aufruf darf also unbedingt in der Bildschleife stehen. Ist das Fenster das
modale, kommt sein Schleier mit.

Das Fenster kommt dabei auch in der **Reihenfolge** nach vorn, ohne den Fokus
zu nehmen: was obenauf zu sehen ist, bekommt im nächsten Bild auch die Klicks.
Vorher lag es nach einem Klick ins Fenster darunter wieder dahinter -- man sah
einen Knopf, und der Klick ging an das Fenster, das man nicht sah.

**Menüs, Klapplisten und Tooltip** liegen über *allen* Fenstern und sind
deshalb vom selben Problem betroffen — ein Tooltip folgt der Maus und landet
also regelmäßig über einer Zeichenfläche. Für sie gibt es `GUI_DRAW_TOP()`,
und `GUI_DRAW` lässt sie mit `GUI_DRAW(FALSE)` weg. Das gilt für das
Kontextmenü wie für ein aufgeklapptes Menü der Menüleiste und eine offene
Klappliste: Sie liegen auch über einem Fenster, das vor ihrem eigenen steht
— der Klick geht ja auch an sie. Nur bei einem vergrößerten oder
zugeschnittenen Fenster im Entwurfsmodus (`GUI_WINDOW_ZOOM`,
`GUI_WINDOW_CLIP`) bleiben sie bei ihrem Fenster.

```basic
GUI_UPDATE()
GUI_DRAW(FALSE)                             ' Fenster, ohne die obenauf-Schicht
' ... hier malt das Programm in seine Zeichenflächen ...
IF dialogOffen THEN GUI_DRAW_WINDOW(dlg)
GUI_DRAW_TOP()                              ' Menüs, Klapplisten, Tooltip, zuletzt
FLIP()
```

Warum nicht einfach zweimal zeichnen: Tooltip und Kontextmenü haben einen
halbdurchsichtigen Schlagschatten. Zweimal übereinander ist er dunkler — und
zwar **nur dort, wo das eigene Zeichnen die erste Fassung nicht zugedeckt
hat**, also genau an einer Kante. Bei Fenstern (`GUI_DRAW_WINDOW`) bleibt das
ein bekannter Rest: liegt ein Fenster teilweise außerhalb des selbst
gezeichneten Bereichs, wird sein Glanz dort zweimal aufgetragen. Ein Dialog
mitten auf der Fläche ist davon nicht betroffen.

(Für echte Fenster-Überlappung/Occlusion ein Render-Target nutzen.)

### Wann `GUI_CLICKED` bei einem Schalter meldet

Ein Button setzt sein Flag beim **Loslassen**, eine Checkbox (und Toggle,
Radio) kippt schon beim **Drücken** — für den Abfragenden ist beides „in
diesem Frame angeklickt", und in beiden Fällen ist es genau ein Frame lang
TRUE. Der Zustand selbst kommt weiterhin aus `GUI_CHECKED`:

```basic
IF GUI_CLICKED(cbSichtbar) THEN
    ebene_sichtbar = GUI_CHECKED(cbSichtbar)
END IF
```

Bis 2026-09-01 blieb `GUI_CLICKED` auf einem Schalter **stumm** — immer
FALSE, ohne Fehler. Zwei Editor-Piloten (Tilemap und Sprite) hatten dadurch
denselben toten Schalter: das Häkchen kippte, die Ebene blieb sichtbar. Wer
mit einer älteren Runtime testet, prüft stattdessen jeden Frame, ob sich
`GUI_CHECKED` gegenüber dem eigenen Zustand geändert hat.

## Tabelle

```basic
GUI_TABLE(win, x, y, w, h[, headers, cells]) -> GUI_WIDGET
```

Persistente Tabelle mit **fixierter Kopfzeile** und **scrollbarem Body**
(vertikal + horizontal). Komplement zum Immediate-Mode-`UI_TABLE`: die Daten
leben am Widget, gesetzt einmal beim Aufbau (oder jederzeit per Setter) statt
jeden Frame neu übergeben.

Daten gleich beim Anlegen mitgeben (beide Arrays oder keins) — oder leer
anlegen und später setzen:

```basic
DIM headers AS ARRAY OF STRING
headers = SPLIT$("Name|HP|Level", "|")

DIM cells[3, 3] AS STRING
' ... cells füllen ...

DIM tbl AS GUI_WIDGET
tbl = GUI_TABLE(win, 10, 40, 280, 160, headers, cells)
' alternativ:
'   tbl = GUI_TABLE(win, 10, 40, 280, 160)
'   GUI_TABLE_HEADERS(tbl, headers)
'   GUI_TABLE_ROWS(tbl, cells)
```

**Setter** (jederzeit, z. B. bei Daten-Updates):

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_HEADERS(tbl, headers)` | Spaltentitel (1D `ARRAY OF STRING`) |
| `GUI_TABLE_ROWS(tbl, cells)` | Datenzeilen (2D `ARRAY OF STRING`); Zeilen dürfen kürzer oder länger sein als der Kopf |
| `GUI_TABLE_COL_WIDTHS(tbl, widths)` | Pixelbreite pro Spalte (1D `ARRAY OF INTEGER`); `NIL` = gleichmäßig verteilen |

**Bedienung & Polling:**

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_SELECTED(tbl)` | persistent selektierte Zeile (-1 wenn keine) |
| `GUI_TABLE_SET_SELECTED(tbl, row)` | Selektion programmatisch setzen (-1 = keine; out-of-range → -1) |
| `GUI_TABLE_CLICKED(tbl)` | nur im Frame des Klicks die geklickte Zeile, sonst -1 |
| `GUI_TABLE_ROW_COUNT(tbl)` | Anzahl Datenzeilen |

**Verhalten:**
- Kopfzeile ist fixiert; der Body scrollt je nach Inhalt.
- **Mausrad** scrollt vertikal (über dem Body), **Scrollbalken-Drag** auf beiden Achsen.
- Klick auf eine Zeile **selektiert** sie persistent (zweites Highlight unter dem Hover).
- Schrumpfen die Daten unter den selektierten Index, fällt die Selektion auf -1.

### Die Spaltenzahl ist frei

Sie ergibt sich aus der **breitesten Angabe**: kürzere Zeilen als der Kopf sind
einfach leer, längere erweitern die Tabelle (der Kopf bekommt dann leere Titel).
Es gibt keine Reihenfolge, die man einhalten müsste — Zeilen vor dem Kopf zu
setzen ist genauso in Ordnung wie umgekehrt.

### Zellen: mehr als Text

Jede Zelle trägt Text, eigene **Vorder- und Hintergrundfarbe**, eine
**Ausrichtung** und eine **Art**:

| Art | Was gezeichnet wird |
|---|---|
| `text` | der Text (Vorgabe) |
| `bild` | ein IMAGE, in die Zelle eingepasst (Seitenverhältnis bleibt) |
| `haken` | Ankreuzfeld — **Klick schaltet um**, die Tabelle macht das selbst |
| `balken` | Fortschrittsbalken (`wert` 0..1), der Text liegt mittig darauf |
| `knopf` | Schaltfläche; welche Spalte getroffen wurde, sagt `GUI_TABLE_CLICKED_COL` |

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_SET_CELL(tbl, row, column, text$)` | Zellinhalt |
| `GUI_TABLE_GET_CELL(tbl, row, column)` | Zellinhalt lesen |
| `GUI_TABLE_CELL_COLOR(tbl, row, column, foreground, background)` | Farben; `-1` = nicht gesetzt |
| `GUI_TABLE_GET_CELL_COLOR(tbl, row, column, role$)` | gesetzte Farbe der Zelle lesen: `fg` (Schrift) oder `bg` (Fläche); `-1` = nicht gesetzt |
| `GUI_TABLE_CELL_ALIGN(tbl, z, s, "links"/"mitte"/"rechts")` | Ausrichtung dieser Zelle |
| `GUI_TABLE_CELL_KIND(tbl, row, column, kind$)` | Art (siehe Tabelle oben) |
| `GUI_TABLE_CELL_IMAGE(tbl, row, column, image)` | Bild setzen (setzt die Art gleich mit) |
| `GUI_TABLE_CELL_VALUE(tbl, row, column, value)` / `GUI_TABLE_GET_VALUE(...)` | Haken (0/1) bzw. Balken (0..1) |
| `GUI_TABLE_ROW_COLOR(tbl, row, foreground, background)` | ganze Zeile färben — **ein** Aufruf statt einer je Spalte |
| `GUI_TABLE_GET_ROW_COLOR(tbl, row, role$)` | Farbe der Zeile lesen: `fg` oder `bg`; `-1` = nicht gesetzt |
| `GUI_TABLE_COL_ALIGN(tbl, column, align$)` | Ausrichtung der ganzen Spalte |

**Farben in drei Stufen:** Zelle → Zeile → Zebra. `-1` heißt „nicht gesetzt"
und reicht an die nächste Stufe weiter — so färbt man mit einem Aufruf eine
ganze Zeile und lässt trotzdem einzelne Zellen ausscheren. Auswahl und Hover
liegen **halbdurchsichtig darüber**: eine eigene Zellfarbe deckt sie nicht zu.

### Zeilen einzeln pflegen

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_ADD_ROW(tbl, cells)` | Zeile anhängen → neuer Zeilenindex |
| `GUI_TABLE_REMOVE_ROW(tbl, row)` | Zeile entfernen (die Auswahl rutscht mit) |
| `GUI_TABLE_CLEAR(tbl)` | alle Zeilen weg |

### Sortieren

Ein **Klick auf die Kopfzelle** sortiert, ein zweiter dreht die Richtung um; ein
kleiner Pfeil zeigt an, wonach gerade sortiert ist. Sortiert wird
**zahlenweise**, wenn beide Zellen als Zahl lesbar sind, sonst textweise — ohne
das stünde `100` vor `9`.

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_SORT(tbl, column, descending)` | programmgesteuert; Spalte `< 0` hebt die Sortierung auf |
| `GUI_TABLE_SORT_COL(tbl)` / `GUI_TABLE_SORT_DESC(tbl)` | aktuelle Sortierung lesen |

### Filtern

`GUI_TABLE_SET(tbl, "filterzeile", 1)` blendet unter dem Kopf eine Zeile mit
einem kleinen Eingabefeld je Spalte ein. Hineinklicken und tippen filtert die
Spalte nach **Teiltext**, Groß-/Kleinschreibung egal; `ESC` oder `Enter`
beendet die Eingabe. Mehrere Spalten wirken zusammen (UND).

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_FILTER(tbl, column, text$)` | Filter setzen (leerer Text = kein Filter) |
| `GUI_TABLE_GET_FILTER(tbl, column)` | gesetzten Filter lesen |

### Bedienung wie bei der Liste

Was eine Liste bequem macht, kann die Tabelle im **Zeilenmodus** genauso:

* **Doppelklick oder Enter** auf eine Zeile meldet `GUI_DOUBLE_CLICKED(tbl)`
  ein Bild lang — „öffnen“ ohne eigene Doppelklick-Erkennung. Ein Doppelklick
  auf eine bearbeitbare Textzelle bearbeitet sie weiterhin, statt zu melden;
  einer auf eine Zelle der Art `knopf` oder `haken` sind zwei Klicks darauf
  (`GUI_TABLE_CLICKED`), kein Doppelklick der Zeile.
* **F2** bearbeitet die erste freigegebene Textspalte der gewählten Zeile
  (`GUI_TABLE_COL_EDIT`, in Anzeige-Reihenfolge). Im Zellmodus bearbeitet F2
  wie bisher die aktuelle Zelle.
* **Tippen springt** zur nächsten Zeile, deren Text in der Sortierspalte (ohne
  Sortierung: in der ersten sichtbaren Spalte) so anfängt; innerhalb einer
  Sekunde Getipptes ist ein Wort, dieselbe Taste mehrmals läuft durch alle
  Treffer.
* **Rechtsklick wählt** die Zeile unter der Maus, damit ein Kontextmenü sich
  auf sie bezieht; eine Mehrfachauswahl bleibt stehen, wenn die Zeile
  dazugehört.
* Das **Mausrad** rollt weich (siehe [Übergänge](#übergänge)), die
  **Zeile unter der Maus** blendet ein.
* **Leer-Hinweis**: steht keine Zeile da (keine Daten oder kein Treffer im
  Filter), zeigt die Tabelle den Text aus `GUI_TABLE_PLACEHOLDER`.

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_PLACEHOLDER(tbl, text$)` | Hinweis, wenn keine Zeile zu sehen ist („Keine Treffer“); steht in der `.dhform` |
| `GUI_TABLE_PLACEHOLDER$(tbl)` | der gesetzte Hinweis (`""` = keiner) |

### Feste Spalten

`GUI_TABLE_SET(tbl, "feste_spalten", 2)` lässt die ersten zwei Spalten beim
waagerechten Scrollen stehen — die Kennung bleibt sichtbar, während man nach
rechts durch die Daten wandert. **Sobald tatsächlich seitwärts gescrollt ist**,
markiert eine etwas kräftigere Trennlinie das Ende des festen Blocks; bei
stehender Tabelle bleibt sie weg, weil sie dort nichts erklären würde. Bewusst
nicht in der Akzentfarbe: die bedeutet überall sonst „ausgewählt/aktiv".

Alles, was Spalten verortet, geht über **eine** Quelle (`col_x` für die Lage,
`col_clip` für den sichtbaren Bereich) — Treffertest *und* Zeichnen benutzen
sie. Ein fester Block wäre sonst der sicherste Weg, beide auseinander laufen zu
lassen: man klickt auf „Name" und trifft die Spalte, die darunter
durchgescrollt ist.

Mehr feste Spalten anzugeben als vorhanden sind wird gedeckelt.

### Spalten umsortieren

Aus (ein versehentlicher Zug am Kopf würde sonst die Anordnung zerwürfeln, und
zurück geht es nur von Hand). Mit
`GUI_TABLE_SET(tbl, "spalten_verschiebbar", 1)` lässt sich eine **Kopfzelle
seitwärts ziehen**; die Spalte tauscht live den Platz, sobald sie über die
Mitte des Nachbarn kommt.

**Klick und Zug sind dieselbe Geste.** Erst beim Loslassen steht fest, was
gemeint war: ohne Bewegung wird sortiert, ab 5 px Bewegung wurde verschoben.
Ohne diese Unterscheidung würde jedes Verschieben nebenbei auch noch sortieren.

Auch hier gilt: **die Daten werden nicht umgestellt.** `col_order` bildet nur
Anzeige-Position → Datenspalte ab. `GUI_TABLE_GET_CELL(tbl, r, 0)` liefert nach
dem Verschieben immer noch dieselbe Spalte — eine Spaltennummer, die dein
Programm sich gemerkt hat, bleibt gültig.

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_MOVE_COL(tbl, from_pos, to_pos)` | Spalte verschieben (Anzeige-Positionen) |
| `GUI_TABLE_COL_AT(tbl, pos)` | welche **Datenspalte** steht an dieser Position? |
| `GUI_TABLE_COL_POS(tbl, column)` | an welcher Position steht diese Datenspalte? |
| `GUI_TABLE_RESET_COLS(tbl)` | ursprüngliche Reihenfolge |

Feste Spalten zählen nach **Position**: schiebt man eine Spalte nach vorn, wird
sie mit fest. Die Reihenfolge wird im `.dhform` mitgespeichert.

### Mehrfach-Auswahl

Aus (dann verhält sich die Tabelle wie bisher: eine Zeile). Mit
`GUI_TABLE_SET(tbl, "mehrfachauswahl", 1)`:

- **Strg+Klick** nimmt eine Zeile dazu oder heraus
- **Umschalt+Klick** wählt den Bereich ab der zuletzt angeklickten — in der
  **sichtbaren** Reihenfolge, denn das ist es, was man zwischen beiden Klicks
  sieht (über die Datenzeilen zu gehen träfe bei sortierter Tabelle etwas ganz
  anderes)
- normaler Klick ersetzt die Auswahl

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_SEL_COUNT(tbl)` | Anzahl gewählter Zeilen |
| `GUI_TABLE_SEL_ROW(tbl, i)` | i-te gewählte **Datenzeile**, in Klick-Reihenfolge |
| `GUI_TABLE_IS_SELECTED(tbl, row)` | ist diese Datenzeile gewählt? |
| `GUI_TABLE_SELECT(tbl, row, on)` | Zeile dazunehmen / herausnehmen |
| `GUI_TABLE_CLEAR_SELECTION(tbl)` | Auswahl leeren |

`GUI_TABLE_SELECTED` liefert weiterhin die **zuletzt angeklickte** Zeile —
vorhandener Code, der nur diese kennt, läuft unverändert. Beim Einschalten wird
eine bestehende Einzelauswahl übernommen; beim Löschen einer Zeile rücken alle
Indizes dahinter nach (sonst zeigte die Auswahl danach auf andere Zeilen).

### Zellen direkt bearbeiten

**Doppelklick** auf eine Textzelle einer freigegebenen Spalte öffnet ein
Eingabefeld genau in dieser Zelle. `Enter` übernimmt, `ESC` nimmt zurück, ein
Klick woanders übernimmt ebenfalls (wie überall sonst auch — zurücknehmen geht
mit `ESC`).

```basic
GUI_TABLE_COL_EDIT(tbl, 1, TRUE)     ' Spalte 1 freigeben
```

Ohne Freigabe passiert beim Doppelklick nichts: eine Tabelle, in die man
versehentlich überall hineinschreiben kann, wäre schlimmer als eine ohne
Bearbeitung. Nur `text`-Zellen sind betroffen — ein Haken schaltet ohnehin per
Klick um, ein Balken oder Bild hat keinen Text zum Tippen.

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_COL_EDIT(tbl, column, on)` | Spalte für die Bearbeitung freigeben |
| `GUI_TABLE_EDITING_ROW(tbl)` / `GUI_TABLE_EDITING_COL(tbl)` | welche Zelle gerade bearbeitet wird (`-1` = keine) |

Beim Übernehmen feuert `on_change` und die Ansicht (Sortierung + Filter) wird
neu gebaut — **erst dann**, nicht bei jeder Taste: sonst spränge die Zeile
einem beim Tippen unter dem Finger weg.

**Der Editor kann dasselbe wie ein `TextInput`** — beide benutzen dieselbe
Routine, es gibt die Logik also nur einmal: Schreibmarke, Pfeiltasten,
`Pos1`/`Ende`, `Rücktaste`, `Entf`, `Strg+A/C/V/X`, **Text markieren** (mit
Umschalt+Navigation oder durch Ziehen mit der Maus im Feld), und er schiebt den
Text mit, wenn er länger ist als die Zelle.

Beim Öffnen ist der **ganze Inhalt markiert** — das erste Tippen ersetzt ihn
also, statt ihn zu verlängern. Genau das erwartet man, wenn man eine Zelle zum
Überschreiben aufmacht. (Der öffnende Doppelklick selbst setzt die Marke
deshalb *nicht*; erst nach dem Loslassen hört der Editor auf die Maus. Sonst
hätte derselbe Klick die Markierung sofort wieder aufgehoben.)

> **Achtung bei `ESC`:** wenn dein Programm `ESC` zum Beenden benutzt, frag
> vorher `GUI_TABLE_EDITING_ROW(tbl) < 0` ab — sonst beendet dieselbe Taste
> das Programm, mit der man eine Eingabe zurücknehmen will (so macht es die
> Demo).

### Gitter: Zellmodus

Eine Tabelle zeigt Zeilen; ein **Gitter** bearbeitet Zellen. Beides ist
dasselbe Widget. `GUI_GRID` legt eine Tabelle an, die als Gitter anfängt
(Zellmodus, jede Spalte bearbeitbar, leere Zeilen), und
`GUI_TABLE_SET(tbl, "zellmodus", 1)` macht jede vorhandene Tabelle dazu —
Sortieren, Filter, feste Spalten und Zellarten bleiben, wie sie sind.

```basic
DIM kopf[3] AS STRING
kopf[0] = "Artikel" : kopf[1] = "Menge" : kopf[2] = "Farbe"
DIM gt AS GUI_WIDGET : gt = GUI_GRID(win, 10, 10, 400, 240, kopf, 5)
GUI_TABLE_COL_TYPE(gt, 1, "ganz")              ' nur ganze Zahlen
GUI_TABLE_COL_CHOICES(gt, 2, farben)           ' Auswahlliste
GUI_TABLE_SET(gt, "zeilen_anhaengen", 1)       ' Enter unter der letzten Zeile legt eine an
```

Bedienung wie in einer Tabellenkalkulation:

| Taste | Wirkung |
|---|---|
| Pfeile, `Bild`, `Pos1`/`Ende` | aktuelle Zelle bewegen (`Strg+Pos1/Ende` = erste/letzte Zelle) |
| Umschalt + Bewegung, Maus ziehen, Umschalt+Klick | Bereich aufziehen |
| `Tab` / `Umschalt+Tab` | eine Zelle weiter / zurück, am Zeilenende in die nächste Zeile; **`Strg+Tab`** verlässt das Gitter |
| Tippen | bearbeitet die Zelle und **ersetzt** den Inhalt |
| `Enter` / `F2` | Zelle bearbeiten; in der Bearbeitung übernimmt `Enter` und rückt eine Zeile tiefer |
| `Entf` / `Rücktaste` | Bereich leeren (nur bearbeitbare Zellen) |
| `Leertaste` | Hakenzelle umschalten |
| `Strg+A` / `Strg+C` / `Strg+X` / `Strg+V` | alles wählen / Bereich kopieren / ausschneiden / ab der Zelle einfügen |

Kopiert wird **Tabulator-Text** (Zellen durch Tabulator, Zeilen durch
Umbruch) — genau das, was jede Tabellenkalkulation beim Einfügen versteht und
beim Kopieren liefert. Beim Einfügen gilt die Spalte: eine gesperrte Spalte
oder ein Wert, der nicht passt (Buchstaben in einer Zahlenspalte, ein Eintrag,
der nicht in der Auswahl steht), wird **übergangen**, nicht halb geschrieben;
`GUI_TABLE_PASTE` sagt, wie viele Zellen es wirklich wurden.

**Der Bereich ist ein Rechteck in der sichtbaren Reihenfolge** — nach dem
Sortieren also das, was man sieht, nicht das, was in den Datenzeilen
nebeneinander läge. Nach außen bleiben alle Angaben Datenzeilen und
Datenspalten, wie überall bei der Tabelle.

| Built-in | Rückgabe | Wirkung |
|---|---|---|
| `GUI_GRID(win, x, y, w, h, headers, rows = 0)` | GUI_WIDGET | Tabelle im Zellmodus, alle Spalten bearbeitbar |
| `GUI_TABLE_CURRENT_ROW(tbl)` / `GUI_TABLE_CURRENT_COL(tbl)` | INTEGER | aktuelle Zelle (-1 = keine) |
| `GUI_TABLE_SET_CURRENT(tbl, row, column)` | — | aktuelle Zelle setzen und ins Bild rollen (`-1, -1` = keine) |
| `GUI_TABLE_RANGE(tbl)` | TUPLE | `(anker_zeile, anker_spalte, zeile, spalte)` des Bereichs |
| `GUI_TABLE_SELECT_RANGE(tbl, anchor_row, anchor_column, row, column)` | — | Bereich setzen |
| `GUI_TABLE_COPY$(tbl)` | STRING | Bereich als Tabulator-Text |
| `GUI_TABLE_PASTE(tbl, text$)` | INTEGER | Tabulator-Text ab der aktuellen Zelle einfügen; Zahl der geschriebenen Zellen |
| `GUI_TABLE_COL_TYPE(tbl, column, kind$)` | — | `text`, `ganz`, `zahl`, `auswahl` oder `datum` (beim Bearbeiten klappt der Monat unter der Zelle auf; ein Tag schreibt `JJJJ-MM-TT`) |
| `GUI_TABLE_COL_CHOICES(tbl, column, entries)` | — | Einträge einer Auswahlspalte (macht sie zur Auswahl) |

Eine **Zahlenspalte** nimmt beim Tippen nur, was eine Zahl werden kann
(`-` als Zwischenstand, bei `zahl` ein Komma oder Punkt); übernommen wird nur
eine echte Zahl. Eine **Auswahlspalte** öffnet statt des Eingabefelds ihre
Liste unter der Zelle: Pfeile wählen, ein Buchstabe springt, `Enter` oder
Klick übernimmt. Die Liste liegt in der oberen Schicht — über einer
Zeichenfläche braucht sie wie ein Tooltip `GUI_DRAW_TOP()`.

**Auch ohne Zellmodus** bewegen jetzt Pfeile, `Bild` und `Pos1`/`Ende` die
gewählte Zeile, sobald die Tabelle den Fokus hat. Bis Stufe 30 nahm eine
Tabelle mit Fokus überhaupt keine Taste an.

### Zeilennummern: Daten oder Ansicht?

**Alle Zeilenangaben nach außen sind DATENzeilen.** Sortieren und Filtern
stellen die Daten nicht um, sie bauen nur eine Ansicht darüber — eine
Zeilennummer, die dein Programm sich gemerkt hat, zeigt also weiter auf
denselben Eintrag. (Würde stattdessen sortiert werden, zeigte jede gemerkte
Nummer nach dem ersten Kopfklick auf etwas anderes.)

Um die Tabelle in der **sichtbaren** Reihenfolge durchzugehen:

```basic
DIM i AS INTEGER
FOR i = 0 TO GUI_TABLE_VIEW_COUNT(tbl) - 1
    DIM r AS INTEGER : r = GUI_TABLE_VIEW_ROW(tbl, i)   ' -> Datenzeile
    PRINT GUI_TABLE_GET_CELL(tbl, r, 0)
NEXT
```

### Aussehen und Verhalten einstellen

Ein Setter mit Schlüsselwort statt einem Built-in je Schalter (wie bei
`chart`); ein unbekannter Schlüssel zählt die gültigen auf.

```basic
GUI_TABLE_SET(tbl, "zeilenhoehe", 38)    ' Bilder brauchen Platz
GUI_TABLE_SET(tbl, "kopfhoehe", 26)
GUI_TABLE_SET(tbl, "zebra", 1)
GUI_TABLE_SET(tbl, "gitter", 0)
GUI_TABLE_SET(tbl, "filterzeile", 1)
GUI_TABLE_SET(tbl, "sortierbar", 0)         ' Kopfklick sortiert nicht mehr
GUI_TABLE_SET(tbl, "spalten_ziehbar", 0)    ' Spaltenkante nicht mehr ziehbar
PRINT GUI_TABLE_GET(tbl, "spalten")         ' Spaltenzahl
```

**Spaltenbreiten mit der Maus:** die Kante zwischen zwei Kopfzellen lässt sich
ziehen (Fangbereich ±4 px). Beim ersten Zug übernimmt die Tabelle die bis dahin
errechneten Breiten als eigene Werte — sonst spränge sie beim Loslassen zurück.

### Speichern

`.dhform` bleibt lesbar: eine schlichte Textzelle wird weiterhin als **String**
geschrieben, nur eine mit Farbe/Art/Bild als Objekt. Beide Formen werden
gelesen, ältere Dateien laufen unverändert.

> **Zum Anschauen:** [examples/157_gui_tabelle.dh](../examples/157_gui_tabelle.dh)
> — Serverliste mit Ampel-Bildern, Auslastungsbalken, Favoriten-Haken und
> Aktionsknopf; sortierbar, filterbar, Spalten ziehbar.

### An eine Datenbank hängen

Das Muster ist immer dasselbe: **die Datenbank ist die Wahrheit, die Tabelle
ihre Ansicht.** Jede Zeile merkt sich ihren Schlüssel; weil Sortieren und
Filtern die Datenzeilen nicht umstellen, bleibt diese Zuordnung gültig.

```basic
IMPORT "db"
DIM r AS DB_RESULT
r = DB_QUERY(db, "SELECT id, name, punkte FROM spieler ORDER BY id")
WHILE DB_NEXT(r)
    DIM z AS ARRAY OF STRING
    z = SPLIT$(DB_GET_STRING(r, 1) + "|" + STR$(DB_GET_INT(r, 2)), "|")
    GUI_TABLE_ADD_ROW(tbl, z)
    zeilenId[n] = DB_GET_INT(r, 0)      ' Datenzeile -> Datenbank-id
    n = n + 1
WEND
```

Beim Bearbeiten schreibt man zurück, sobald die Bearbeitung *endet* — den alten
Wert merkt man sich beim Öffnen:

```basic
DIM jetzt AS INTEGER : jetzt = GUI_TABLE_EDITING_ROW(tbl)
IF jetzt >= 0 AND warZeile < 0 THEN
    warZeile = jetzt : altText = GUI_TABLE_GET_CELL(tbl, jetzt, 0)
ELIF jetzt < 0 AND warZeile >= 0 THEN
    IF GUI_TABLE_GET_CELL(tbl, warZeile, 0) <> altText THEN
        DB_EXEC(db, "UPDATE spieler SET name = ? WHERE id = ?", _
                GUI_TABLE_GET_CELL(tbl, warZeile, 0), zeilenId[warZeile])
    END IF
    warZeile = -1
END IF
```

Beim Löschen mehrerer Zeilen: **erst alle Schlüssel einsammeln, dann löschen** —
während des Löschens verschieben sich die Zeilennummern der Tabelle.

> **Zum Anschauen:** [examples/158_gui_tabelle_sqlite.dh](../examples/158_gui_tabelle_sqlite.dh)
> — die gelösten Level aus `pyramid_pusher.db` in der Tabelle: sortieren,
> filtern, umbenennen (`UPDATE`), löschen (`DELETE` in einer Transaktion).
> Die Demo arbeitet auf einer **Kopie** (`VACUUM INTO`); die Originaldatei wird
> nur gelesen. Eine Demo, die den Spielstand des Nutzers ändert, wäre eine
> schlechte Demo.

Zeilengruppen stehen in der **Baumtabelle** (`GUI_TREETABLE`, weiter unten) -- sie ist dieselbe Tabelle mit dem Schalter `baum`.
- Optionaler `GUI_ON_CHANGE(tbl, funcref)`-Callback feuert bei Selektionswechsel.
- Farben folgen dem Theme (`GUI_SET_COLOR(tbl, ...)` überschreibt pro Widget: bg/fg/border/accent).

```basic
GUI_UPDATE()
GUI_DRAW()
IF GUI_TABLE_CLICKED(tbl) >= 0 THEN
    PRINT "Zeile " + STR$(GUI_TABLE_SELECTED(tbl)) + " gewaehlt"
END IF
```

**Beispiel:** [examples/81_table_select.dh](../examples/81_table_select.dh) zeigt
beide Tabellen (Retained `gui` + Immediate `ui`) nebeneinander.

**Wie groß darf sie werden?** Gezeichnet werden nur die sichtbaren Zeilen --
Rollen und Bedienen bleiben auch bei einer Million Zeilen flüssig (2 bis 4 ms
je Bild). Gemessen mit einer Million Zeilen zu fünf Spalten: Füllen per
`GUI_TABLE_ADD_ROW` rund 0,7 s, Sortieren 0,13 s, Filtern 0,04 s, eine Zelle
setzen (auch in einer sortierten oder gefilterten Tabelle) 3 ms, Speicher
rund 350 MB. Kurze Zelltexte (bis 22 Byte) kosten keine eigene Zuteilung.
Für Datenmengen, die nicht in den Speicher passen: die virtuelle Tabelle.

### Virtuelle Tabelle

Bei Millionen Zeilen aus einer Datenbank muss die Tabelle sie nicht alle
halten. `GUI_TABLE_VIRTUAL(tbl, zeilen)` sagt ihr nur, wie viele es sind;
den Inhalt liefert das Programm auf Nachfrage -- immer nur rund um das, was
zu sehen ist. Weit entfernte Zeilen vergisst die Tabelle wieder, der
Speicher bleibt klein, egal wie lang sie ist.

| Built-in | Wirkung |
|---|---|
| `GUI_TABLE_VIRTUAL(tbl, rows)` | virtueller Modus mit dieser Zeilenzahl; nochmals gerufen (etwa nach einem anderen Filter): neue Zahl, alles Gelieferte veraltet |
| `GUI_TABLE_NEED_FROM(tbl)` | erste Zeile, die die Tabelle gerade braucht (sichtbar oder eine Seite davor/danach); -1 = nichts |
| `GUI_TABLE_NEED_COUNT(tbl)` | wie viele ab dort am Stück fehlen (höchstens 1000) |
| `GUI_TABLE_SUPPLY(tbl, from, cells)` | Zeilen ab `from` liefern: `ARRAY OF STRING` für eine Zeile, 2D-Feld für mehrere |

```basic
IMPORT "gui"
DIM win AS GUI_WINDOW : win = GUI_WINDOW("Kunden", 0, 0, 600, 400)
DIM tbl AS GUI_WIDGET : tbl = GUI_TABLE(win, 10, 10, 580, 380)
GUI_TABLE_HEADERS(tbl, ["Nr", "Name"])
GUI_TABLE_VIRTUAL(tbl, 5000000)
' je Bild nach GUI_UPDATE:
SUB nachliefern()
    DIM von AS INTEGER : von = GUI_TABLE_NEED_FROM(tbl)
    IF von < 0 THEN EXIT SUB
    DIM r AS INTEGER
    FOR r = von TO von + GUI_TABLE_NEED_COUNT(tbl) - 1
        GUI_TABLE_SUPPLY(tbl, r, [STR$(r), "Kunde " + STR$(r)])
    NEXT
END SUB
```

Mit einer Datenbank liefert eine Abfrage mit `LIMIT anzahl OFFSET von` die
Zeilen, `SELECT COUNT(*)` die Zahl. **Sortieren und Filtern macht das
Programm** (`ORDER BY`, `WHERE`): ein Klick auf den Kopf setzt nur
`GUI_TABLE_SORT_COL`/`GUI_TABLE_SORT_DESC` und lässt alles neu anfragen,
ebenso ein Filter in der Filterzeile (`GUI_TABLE_GET_FILTER`) -- danach mit
`GUI_TABLE_VIRTUAL` die neue Zahl setzen. Auswahl, Tastatur, Bearbeiten und
`GUI_TABLE_GET_CELL` arbeiten mit Zeilennummern wie sonst; eine nicht
gelieferte Zelle ist leer. Nicht virtuell: `GUI_TABLE_ADD_ROW`,
`GUI_TABLE_REMOVE_ROW` und `GUI_TABLE_ROW_COLOR` (Fehler -- Farben je Zelle
gehen), Baumtabellen. `GUI_TABLE_ROWS` und `GUI_TABLE_CLEAR` beenden den
Modus. Höchstens rund 44 Millionen Zeilen bei 24 Punkten Zeilenhöhe (der
Bildlauf rechnet in Punkten).

## Baum (Tree-View)

```basic
DIM tree AS GUI_WIDGET : tree = GUI_TREE(win, 20, 20, 300, 380)
DIM proj AS INTEGER : proj = GUI_TREE_ADD(tree, -1, "Mein Spiel")   ' Wurzel
DIM src  AS INTEGER : src  = GUI_TREE_ADD(tree, proj, "src")        ' Kind von proj
GUI_TREE_ADD(tree, src, "main.dh")
GUI_TREE_EXPAND(tree, proj, TRUE)                                   ' aufgeklappt starten

' jeden Frame:
DIM sel AS INTEGER : sel = GUI_TREE_SELECTED(tree)
IF sel >= 0 THEN PRINT GUI_TREE_LABEL(tree, sel)
```

`GUI_TREE_ADD(tree, parent, label$)` hängt einen Knoten an und liefert seine
**id** (eine ganze Zahl, stabil bis `GUI_TREE_CLEAR`). `parent` ist `-1` für einen
Wurzelknoten, sonst die id eines vorhandenen Knotens — so entsteht die Hierarchie.
Ein Klick auf das Dreieck links klappt einen Knoten auf/zu (oder per
`GUI_TREE_EXPAND`), ein Klick auf die Zeile wählt ihn aus. `GUI_TREE_SELECTED`
liefert die id des gewählten Knotens (`-1` = keiner), `GUI_TREE_LABEL` dessen
Text. `GUI_ON_CHANGE(tree, …)` feuert bei Auswahländerung. Das Mausrad scrollt
lange Bäume. Beispiel: [examples/137_gui_tree.dh](../examples/137_gui_tree.dh).

## Der Dateibaum

Einen Ordner zu zeigen war bis Stand 24 Handarbeit: alle Dateien holen,
sortieren, die Ordner-Knoten daraus bauen, und dann eine Buchführung
mitschleppen, die Knoten-Nummern gegen Dateinamen hält. `GUI_FILETREE` macht
das selbst.

```basic
DIM ft AS GUI_WIDGET : ft = GUI_FILETREE(win, 10, 10, 260, 500, "C:/Projekt")
GUI_FILETREE_FILTER(ft, "*.dh;*.json")        ' leer = alle Dateien
GUI_FILETREE_SKIP(ft, "target;__pycache__")   ' Ordner wie Dateien
GUI_FILETREE_SET(ft, "klick_klappt", 1)       ' Klick auf einen Ordner öffnet ihn
GUI_FILETREE_SET(ft, "auffrischen", 2000)     ' alle zwei Sekunden nachsehen

' jeden Frame:
IF GUI_FILETREE_ACTIVATED$(ft) <> "" THEN oeffne(GUI_FILETREE_ACTIVATED$(ft))
```

**Gelesen wird nur, was zu sehen ist** — die Wurzel und jeder aufgeklappte
Ordner. Ein Projekt mit einem `target`-Ordner darin kostet damit nichts,
solange niemand hineinsieht; und dass jeder Ordner sein Dreieck bekommt, auch
ein leerer, folgt daraus: was darin liegt, weiß man erst, wenn man
hineinsieht, und einmal vorsorglich hineinzusehen ist genau das, was der Baum
vermeidet.

**Nach außen spricht dieses Widget über WEGE, nicht über Knoten-Nummern.**
Die Knotenliste entsteht bei jedem Aufklappen neu, eine Nummer wäre also nur
bis zur nächsten Bewegung gültig. Die Auswahl kommt über ihren Weg zurück;
was zugeklappt wird, fällt aus der Auswahl heraus (wie in jedem
Dateimanager). Ein **Haken** dagegen bleibt: er war eine Entscheidung, und
`GUI_FILETREE_CHECKED_COUNT` zählt auch die Wege mit, die gerade hinter einem
zugeklappten Ordner liegen.

Ein Weg darf von außen voll oder relativ zur Wurzel kommen; heraus kommt
immer der volle, in der Schreibweise des Systems. `verborgene` ist aus, also
fehlt alles, dessen Name mit `.` anfängt.

**`auffrischen` ist der Unterschied zwischen einem Baum, der stimmt, und
einem, den man von Hand anstoßen muss.** Eine Datei, die ein anderes Programm
anlegt, steht sonst erst da, wenn das Programm zufällig `GUI_FILETREE_REFRESH`
ruft. Der Takt zählt in Millisekunden; 0 heißt „nie von selbst".

## Häkchen im Baum

`GUI_TREE_SET(tree, "kaestchen", 1)` stellt jeder Zeile ein Kästchen voran —
dieselbe Bedienung wie bei der Liste: **ein Klick aufs Kästchen kippt nur den
Haken**, die Auswahl bleibt, sonst wählte man beim Abhaken jedes Mal um. Mit
Tastatur gehört die **Leertaste** dem Haken und Enter dem Auf- und Zuklappen;
eine Taste für beides ließe den Haken bei jedem Blättern nebenbei kippen.

Ein Haken an einem Ordner gilt **nur für ihn** — er färbt seine Kinder nicht
mit. Wer „alles darunter" braucht, läuft die Kinder selbst ab: ob ein
zugeklappter Ordner seine ungesehenen Dateien mitnimmt, ist eine Frage, die
das Programm beantworten muss, nicht die Laufzeit.

## Baum bedienen wie eine Liste

Was die Liste bequem macht, kann der Baum genauso:

* **Doppelklick** auf einen Knoten meldet `GUI_DOUBLE_CLICKED(tree)` ein Bild
  lang (ein Ast klappt dabei zusätzlich um), **Enter** auf einem Blatt
  ebenso; Enter auf einem Ast klappt ihn wie bisher.
* **F2** benennt den gewählten Knoten um, wenn `GUI_TREE_SET(tree,
  "bearbeitbar", 1)` gesetzt ist — dieselbe Bedienung wie bei der Liste
  (Enter oder Klick daneben übernimmt, ESC nimmt zurück, `GUI_TREE_EDITED`
  meldet es, `GUI_TREE_EDIT` beginnt es vom Programm aus). Beim **Dateibaum**
  nicht: sein Name ist der Name einer Datei, umbenennen muss das Programm
  selbst (`RENAME`), der Baum zeigt es danach.
* **Tippen springt** zum nächsten sichtbaren Knoten, der so anfängt;
  **Pos1/Ende** und **Bild auf/ab** springen wie in der Liste.
* **Rechtsklick wählt** den Knoten unter der Maus; eine Mehrfachauswahl
  bleibt stehen, wenn er dazugehört.
* **Rollbalken** rechts, sobald nicht alles hineinpasst (Griff ziehen, Klick
  in die Rinne), und das **Mausrad** rollt weich.
* **Leer-Hinweis** über `GUI_TREE_PLACEHOLDER`.

`bearbeitbar` und der Hinweis stehen in der `.dhform`.

## Reiter im Fenster

Reiter gab es nur **am Fenster** (`GUI_TABS`). Ein Karteikasten in einer Ecke
— Einstellungen mit drei Karten, eine Werkzeugspalte mit zwei Ansichten —
ließ sich damit nicht bauen.

```basic
DIM tc AS GUI_WIDGET : tc = GUI_TABCONTROL(win, 20, 20, 300, 220)
GUI_TABCONTROL_ADD(tc, "Allgemein")
GUI_TABCONTROL_ADD(tc, "Farben")
DIM feld AS GUI_WIDGET : feld = GUI_TEXTINPUT(win, 40, 70, 200, 26)
GUI_TABCONTROL_ADD_WIDGET(tc, feld, 0)        ' zeigt sich nur auf Seite 0
```

Die Kinder **behalten ihre Lage im Fenster** — eine Seite blendet sie nur ein
oder aus, genau wie die Fenster-Reiter es tun. Nichts wird verschoben, ein
Layout-Behälter auf einer Seite rechnet mit denselben Koordinaten weiter. Ein
Behälter nimmt seine Kinder mit auf die Seite.

Die **Breite der Köpfe** misst die gui je Bild an der echten Schrift; Zeichnen,
Treffertest und `GUI_TABCONTROL_ITEM_RECT` fragen dieselbe Rechnung. Nur vor dem
ersten Bild gilt eine Schätzung an der Zeichenzahl. Passen die Köpfe nicht in
die Breite, werden die breitesten zuerst schmaler und ihr Titel endet mit „…“.

## Gesetzter Text

Text ANZEIGEN konnte die `gui` immer -- eine Beschriftung bricht um, ein
Textbereich rollt. Was fehlte, war Text mit GESTALT: Überschriften, fette
Stellen, Aufzählungen, Codeblöcke, Tabellen, Verweise. Wer ein Handbuch
zeigen wollte, malte es selbst auf eine Zeichenfläche (die IDE tat das mit
180 Zeilen).

```basic
DIM rt AS GUI_WIDGET : rt = GUI_RICHTEXT(win, 10, 10, 600, 400, READALL$("docs/ide.md"))
GUI_RICHTEXT_SET(rt, "codeschrift", monoFont)

' jeden Frame:
IF GUI_RICHTEXT_LINK$(rt) <> "" THEN oeffne(GUI_RICHTEXT_LINK$(rt))
```

Verstanden wird ein Ausschnitt von Markdown: `#`, `##`, `###`, Absätze,
`- ` und `1. ` (auch verschachtelt, je zwei Leerzeichen eine Stufe),
` ``` `-Blöcke, `| Tabellen |`, `> Zitate`, `---`, dazu `**fett**`,
`*kursiv*`, `***beides***`, `~~durchgestrichen~~`, `<u>unterstrichen</u>`,
`` `code` `` und Verweise in eckigen Klammern mit dem Ziel in
runden dahinter. **Was er nicht kennt, steht als
Text da** -- ein Dokument darf an einer unbekannten Zeile nicht
verschwinden.

**Aufeinander folgende Zeilen sind EIN Absatz**, wie in Markdown. Das ist
keine Formsache: Dokumente sind oft von Hand auf 76 Spalten umbrochen, und
Zeile für Zeile gesetzt ergäben sie einen ausgefransten Block, der bei jeder
Fensterbreite gleich schlecht aussieht.

**Gesetzt wird in `GUI_UPDATE`, nicht beim Zeichnen.** Nur dort kommen die
Grafik (zum Messen) und der Schreibzugriff zusammen; so kostet ein Dokument
mit zweitausend Zeilen seinen Satz **einmal** statt in jedem Bild. Neu
gesetzt wird, wenn sich Quelle, Breite, Schriftgröße oder Maßstab ändern --
eine Größenänderung des Fensters bricht also neu um, ein Bild ohne
Änderung kostet nichts.

**Fett und kursiv sind echte Schnitte, wo es sie gibt.** Ist die Schrift
per `LOADFONT` geladen und liegt ihr fetter oder kursiver Schnitt daneben
(Segoe UI, Arial, Consolas, Noto, DejaVu ...), setzt der Text damit. Sonst
zeichnet die Laufzeit Fett als zweiten Zug und Kursiv geneigt -- eine
Auszeichnung, die man nicht sieht, wäre schlimmer als eine, die anders
aussieht als erwartet. Ein Verweis ist unterstrichen wie `<u>`.

Eine **Tabellenspalte** wird nie unter ihr breitestes WORT gestaucht: ein
Wort bricht nicht um, es liefe sonst in die Nachbarspalte hinein und klebte
an deren Text. Passt die Tabelle trotzdem nicht, laufen die Spalten über --
sie abzuschneiden versteckte die letzte, und die trägt oft die Erklärung.

**Markieren und Suchen.** Ziehen mit der Maus markiert, ein Doppelklick
nimmt das Wort, Strg+A alles, Strg+C kopiert. Eine Stelle ist dabei (Zeile,
Zeichen im **Zeilentext**) -- die Wörter einer gesetzten Zeile, mit einem
Leerzeichen, wo zwischen ihnen Platz ist. Deshalb findet die Suche auch
`Zwei Hunde` über die Wortgrenze, und Kopiertes ist lesbarer Text statt
aneinandergeklebter Wörter; die Leerzeilen, die der Satz unter einer
Überschrift einschiebt, kommen nicht mit. `FIND_NEXT` sucht ab dem ANFANG
der Auswahl plus eins -- so kommt man von einer markierten Fundstelle zur
nächsten und ohne Auswahl zur ersten.

```basic
anzahl = GUI_RICHTEXT_MARK_ALL(rt, suche$)     ' alle schwach hervorheben
IF GUI_RICHTEXT_FIND_NEXT(rt, suche$) < 0 THEN PRINT "nicht gefunden"
PRINT GUI_RICHTEXT_SELECTION$(rt)              ' die markierte Fundstelle
```

Gemessen wird die Stelle unter der Maus erst im nächsten `GUI_UPDATE`: der
Druck kommt an einer Stelle an, an der es keine Grafik zum Messen gibt, und
eine geschätzte Stelle wäre bei Proportionalschrift sichtbar daneben. Ein
neuer Text (oder ein neuer Satz nach einer Größenänderung) hebt die Auswahl
auf -- ihre Stellen zeigten in den alten Satz.

**Nicht dabei:** Bilder, Aufzählungen mit eigener Nummerierung,
verschachtelte Tabellen, HTML, Umschalt+Klick zum Erweitern einer Auswahl.

## Uhrzeit

Das Gegenstück zum Datumswähler:

```basic
DIM tp AS GUI_WIDGET : tp = GUI_TIMEPICKER(win, 20, 20)
GUI_SET_TIME(tp, "07:30")
GUI_TIMEPICKER_SET(tp, "schritt", 5)      ' die Minute in Fuenferschritten
PRINT GUI_TIME$(tp)                        ' "07:30:00"
```

**Nach außen gilt EIN Format, `HH:MM:SS` wie `TIME$()`** -- auch wenn das
Sekundenfeld gar nicht dasteht; hinein darf `HH:MM`. Zwei Formate wären
dieselbe Stolperfalle, die beim Datum vermieden wurde. Eine krumme Angabe
ist ein **Fehler**, kein stilles 00:00: man sähe es sonst erst an dem, was
das Programm daraus macht.

An der Grenze läuft der Wert **um** statt anzuschlagen -- wer von 00
rückwärts dreht, will 23 sehen. Die obere Hälfte eines Feldes zählt hoch,
die untere runter (dieselbe Geste wie am Zahlenfeld); mit der Tastatur
wählen Links/Rechts das Feld und Hoch/Runter den Wert.

## Was es (noch) nicht gibt

Damit man nicht danach sucht — diese Bedienelemente fehlen der `gui`, und
zwar bewusst als Liste, nicht als Versehen. (Zeitwähler und gesetzter Text
standen hier bis Stand 25 und sind jetzt gebaut — die Liste wird kürzer,
nicht länger.)

Im Augenblick steht hier nichts. Akkordeon, Assistent und Baum mit Spalten
waren die letzten drei Punkte und sind seit 2026-09-21 gebaut (Abschnitt
unten). Pfadleiste, Statusleiste mit Feldern und der Überlauf der
Werkzeugleiste standen hier bis Stand 27.

## Akkordeon, Assistent, Baumtabelle

Alle drei legen **keine eigenen Kinder an**: man baut die Felder wie immer
ins Fenster und ordnet sie danach einem Abschnitt, einem Schritt oder (beim
Baum) einer Elternzeile zu. Ein Kind muss NACH seinem Behälter angelegt
sein. Das ist dieselbe Regel wie beim Reiterwerk, und der Grund ist die
Reihenfolge der Treffer: ein Klick geht an das erste Widget, das ihn trifft.

**Akkordeon.** Jeder Abschnitt hat einen Kopf (30 Punkte hoch); ein offener
Abschnitt ist so hoch wie sein Inhalt plus Rand oder so hoch wie
`GUI_ACCORDION_SET_HEIGHT` sagt. Die Lage eines Kindes zählt ab der
Oberkante seines Abschnitts unter dem Kopf. Klappt ein Abschnitt darüber
auf, **wandern die Kinder darunter mit**; ohne das lägen sie über dem
aufgeklappten Inhalt. Ohne `mehrere` ist immer höchstens einer offen.
Tastatur: Pfeile wählen einen Kopf, Enter und Leertaste klappen um. Passt
nicht alles, rollt das Mausrad.

```basic
DIM acc AS GUI_WIDGET : acc = GUI_ACCORDION(win, 10, 10, 300, 360)
GUI_ACCORDION_ADD(acc, "Allgemein")
GUI_ACCORDION_ADD(acc, "Grafik")
DIM vollbild AS GUI_WIDGET : vollbild = GUI_CHECKBOX(win, "Vollbild", 12, 8, FALSE)
GUI_ACCORDION_ADD_WIDGET(acc, vollbild, 1)     ' 12/8 IM Abschnitt "Grafik"
GUI_ACCORDION_OPEN(acc, 1, TRUE)
```

**Assistent.** Oben die Schrittanzeige, unten die Knopfreihe; dazwischen
zeigt der Assistent nur die Kinder des aktuellen Schritts. Auf dem letzten
Schritt heißt Weiter „Fertig". Die Ereignisse gelten **ein Bild lang** wie
`GUI_CLICKED`. Mit `pruefen` geht Weiter erst, wenn die Felder DIESES
Schritts ihre Regeln (`GUI_RULE`) erfüllen. Das erste falsche Feld bekommt
den Fokus. Ein Fehler auf einem späteren Schritt zählt noch nicht, sonst gäbe
es keinen Ausweg. Enter drückt Weiter.

```basic
DIM wz AS GUI_WIDGET : wz = GUI_WIZARD(win, 10, 10, 420, 300)
GUI_WIZARD_ADD(wz, "Konto") : GUI_WIZARD_ADD(wz, "Adresse")
DIM name AS GUI_WIDGET : name = GUI_TEXTINPUT(win, 30, 90, 200, 26, "Name")
GUI_WIZARD_ADD_WIDGET(wz, name, 0)
GUI_RULE(name, "pflicht")
GUI_WIZARD_SET(wz, "pruefen", 1)
' in der Bildschleife:
IF GUI_WIZARD_FINISHED(wz) THEN speichern()
```

**Baumtabelle.** Eine gewöhnliche Tabelle mit dem Schalter `baum`
(`GUI_TABLE_SET(t, "baum", 1)`; `GUI_TREETABLE` legt sie so an). Sortieren,
Filtern, Spaltenbreiten, Zellarten und Auswahl bleiben die der Tabelle.
Anders ist nur die **Ansicht**: Kinder stehen unter ihren Eltern und nur
unter aufgeklappten. Sortiert wird unter Geschwistern, sonst verließe ein
Kind seinen Elternteil. Ein Filter zeigt eine Zeile, wenn sie selbst oder
ein Nachkomme passt, und öffnet den Weg dorthin. Alle Nummern nach außen
sind weiter DATENzeilen; die Reihenfolge auf dem Schirm liefern
`GUI_TABLE_VIEW_COUNT`/`GUI_TABLE_VIEW_ROW`. Wird eine Zeile entfernt,
rücken ihre Kinder zu deren Eltern auf. Ein Klick aufs Dreieck klappt um,
ohne zu wählen. Rechts klappt auf bzw. springt zum ersten Kind, links klappt
zu bzw. springt zu den Eltern.

```basic
DIM tt AS GUI_WIDGET : tt = GUI_TREETABLE(win, 10, 10, 400, 250, ["Name", "Größe"])
DIM ex AS INTEGER : ex = GUI_TREETABLE_ADD(tt, -1, ["examples", ""])
GUI_TREETABLE_ADD(tt, ex, ["hallo.dh", "1 KB"])
GUI_TREETABLE_EXPAND(tt, ex, TRUE)
```

Alle drei stehen vollständig in der `.dhform`: offene Abschnitte, Höhen und
Kinderlagen unter `akkordeon`, Prüfschalter und Knopftexte unter
`assistent`, Elternangaben und Aufgeklapptes unter `table` (`baum`,
`eltern`, `offen`). Das Drachenhauch Studio bietet sie in seiner Bibliothek
an.

Der Assistent teilt seine Breite: die drei Knöpfe sind 112 Punkte breit,
in einem schmalen Assistenten schmaler, damit sie nicht übereinander
liegen.

Beispiel: [`examples/200_gui_akkordeon_assistent.dh`](../examples/200_gui_akkordeon_assistent.dh)
— eine kleine Projektablage mit allen dreien: Einstellungen im Akkordeon,
Ordner und Dateien in der Baumtabelle, neue Einträge über den Assistenten.

## Aussehen ändern (Theme, Metriken, Per-Widget)

Das Aussehen lässt sich auf drei Ebenen steuern:

### 1. Fertige Farbschemata

```basic
GUI_THEME_PRESET("dark")          ' Default (Logo-Cyan), flacher Look
GUI_THEME_PRESET("light")         ' helles Schema, flach
GUI_THEME_PRESET("retro")         ' grün auf schwarz (Terminal)
GUI_THEME_PRESET("contrast")      ' schwarz/gelb, maximaler Kontrast
GUI_THEME_PRESET("modern_dark")   ' PROFESSIONELL: Anthrazit + Cyan, runde Ecken + Schatten
GUI_THEME_PRESET("modern_light")  ' PROFESSIONELL: hell, Windows-11-nah, runde Ecken + Schatten
GUI_THEME_PRESET("system")        ' wie das Betriebssystem: modern hell oder dunkel, mit seinem Akzent
```

**`"system"`** fragt das Betriebssystem (Windows: Registry, macOS:
`defaults`, Linux: GNOME-`gsettings`): steht es auf dunkel, gilt
`modern_dark`, sonst `modern_light`, und die Akzentfarbe ist die des Systems,
wo es eine nennt. Wer während des Laufs nachzieht, fragt `GUI_SYSTEM_DARK()`
(die Antwort gilt zwei Sekunden) und ruft das Preset erneut. Für Prüfungen
legen `DHRT_SYSTEM_DARK=1|0` und `DHRT_SYSTEM_ACCENT=#RRGGBB` die Antwort
fest.

Die beiden **`modern_*`**-Presets sind ein *kompletter* Look: sie setzen nicht nur
die Farben, sondern auch die Metriken (`corner_radius`, `title_h`, `pad`, `shadow`)
— so bekommst du **runde Ecken, einen weichen Fenster-Schatten, eine höhere
Titelleiste und Häkchen-Checkboxen**. Die klassischen Presets (`dark`/`light`/…)
setzen die Metriken auf den flachen Default zurück. Komplettes Beispiel mit
Live-Umschalter: [`examples/128_gui_modern.dh`](../examples/128_gui_modern.dh).

### 2. Einzelne Theme-Farben (global)

```basic
GUI_THEME_SET(schluessel$, farbe)   ' eine Palette-Farbe setzen
GUI_THEME_GET(schluessel$)          ' -> aktuelle Farbe (INTEGER)
GUI_THEME(accent)                   ' Kurzform für GUI_THEME_SET("accent", ...)
```

Gültige Schlüssel: `win_bg`, `win_border`, `title_bg`, `title_bg_focus`,
`title_fg`, `widget_bg`, `widget_border`, `text_fg`, `muted_fg`, `accent`,
`close_hover`, `nebel` (Farbe des Drachenhauch-Nebels, Vorgabe Türkis `#73F2D9`), `reiter` (Fläche des aktiven Reiters der Fensterleiste `GUI_TABS`; -1 = `widget_bg`, die Vorgabe).

```basic
GUI_THEME_SET("win_bg", RGB(20, 20, 30))
GUI_THEME_SET("accent", RGB(255, 160, 60))
```

### 3. Layout-Metriken (Größen)

```basic
GUI_METRIC_SET(schluessel$, wert)   ' eine Metrik setzen (INTEGER-Pixel)
GUI_METRIC_GET(schluessel$)         ' -> aktueller Wert
```

Schlüssel: `title_h` (Titelleisten-Höhe), `slider_h`, `check_size`,
`slider_handle_w`, `caret_period_ms` (Cursor-Blink, eine Phase in ms, Vorgabe 267; der alte Name `caret_period` zählt Sechzigstelsekunden), `pad` (Text-Innenabstand),
`corner_radius` (runde Ecken für Fenster/Titelleiste/Buttons/TextInput/Dropdown/
Progress/Panel + Häkchen-Checkbox; 0 = eckig/flach), `shadow` (weicher
Fenster-Schatten in Pixeln; 0 = aus), `uebergang` (Dauer der Übergänge in
Millisekunden, Vorgabe 120; 0 = springen, siehe [Übergänge](#übergänge)), `nebel` (Drachenhauch-Nebel im Fenstergrund, Stärke in %, 0 = keiner; Farbe aus dem Thema `nebel`, für Flächen die Stildatei-Eigenschaft `nebel`), `reiter_oben` (1 = der aktive Reiter von `GUI_TABS` trägt den Akzent als Strich oben und geht ohne Linie in die Fläche darunter über, wie ein Reiter am Editor; 0 = Unterstrich, Vorgabe); dazu die vier Metriken des plastischen Looks (`gradient`, `gloss`, `bevel`, `verlauf_hoehe`, siehe [Plastischer Look](#plastischer-look-die-glas-themen)). **Hinweis:** Größen, die in die Widget-Maße
einfließen (`check_size`, `slider_h`), wirken nur auf **neu angelegte** Widgets —
am besten vor dem UI-Aufbau setzen. `title_h`/`pad`/`caret_period_ms`/`corner_radius`/
`shadow` wirken sofort.

### 4. Einzelnes Widget einfärben (überschreibt das Theme)

```basic
GUI_SET_COLOR(widget, rolle$, farbe)   ' rolle: "bg" / "fg" / "border" / "accent"
GUI_SET_COLOR(widget, rolle$, -1)      ' Override entfernen (zurück zum Theme)
```

```basic
DIM warn AS GUI_WIDGET
warn = GUI_BUTTON(win, "Löschen", 20, 100, 100, 30)
GUI_SET_COLOR(warn, "bg", RGB(160, 40, 40))   ' nur dieser Button ist rot
```

Auch eine **Beschriftung** (`GUI_LABEL`) zeichnet `"bg"` und `"border"`
(seit 2026.47; ebenso aus der Stildatei) -- für Text auf einer eigenen
Fläche braucht es kein Panel darunter.

Für Knöpfe gibt es zwei Rollen mehr: `"hover"` (unter der Maus) und
`"pressed"` (gedrückt); ohne sie wird der Grund heller bzw. dunkler. Und die
**Schriftfarbe folgt dem Grund**, solange `"fg"` nicht gesetzt ist: auf einem
hellen Knopf dunkel, auf einem dunklen weiß — vorher blieb sie weiß, und ein
gelber Knopf war unlesbar.

**Knopfarten** statt Farben von Hand:

```basic
DIM ok AS GUI_WIDGET : ok = GUI_BUTTON(win, "OK", 20, 200, 100, 30)
DIM loeschen AS GUI_WIDGET : loeschen = GUI_BUTTON(win, "Löschen", 130, 200, 100, 30)
DIM mehr AS GUI_WIDGET : mehr = GUI_BUTTON(win, "Mehr ...", 240, 200, 100, 30)
GUI_BUTTON_VARIANT(ok, "primaer")       ' Akzentfarbe des Themas
GUI_BUTTON_VARIANT(loeschen, "gefahr")  ' rot
GUI_BUTTON_VARIANT(mehr, "umriss")      ' nur Rand, Fläche erst unter der Maus
PRINT GUI_BUTTON_GET_VARIANT$(ok)       ' primary
```

| Art | Aussehen |
|---|---|
| `standard` | wie bisher: Farbe des Themas |
| `primaer` | Akzentfarbe des Themas — für die eine Hauptaktion eines Fensters |
| `erfolg` | grün |
| `warnung` | orange |
| `gefahr` | rot — für Löschen, Verwerfen, Abbrechen eines Laufs |
| `umriss` | kein Grund, doppelter Rand in Akzentfarbe |
| `flach` | keine Fläche, bis die Maus darüber ist (Werkzeugknopf mit Text) |
| `link` | nur Text in Akzentfarbe, unterstrichen unter der Maus |

Eine eigene Farbe (`GUI_SET_COLOR(.., "bg", ..)`) gewinnt vor der Art. Der
Standard-Knopf eines Fensters (`GUI_WINDOW_DEFAULT`) trägt weiter seinen
Akzentrahmen — außer er ist schon `primaer`, dann sagt die Fläche es. Die
Art steht in der `.dhform` als `variant`.

`GUI_RESET()` setzt Theme **und** Metriken wieder auf die Defaults zurück
(und löscht alle Fenster/Widgets).

### 5. Zustand & Schrift pro Widget

```basic
GUI_SET_ENABLED(widget, FALSE)   ' deaktivieren: ausgegraut + nicht interaktiv
GUI_ENABLED(widget)              ' -> BOOLEAN
GUI_SET_FONT(widget, font)       ' eigener TTF-Font (Handle aus LOADFONT, -1 = Default)
GUI_SET_FONT_SIZE(widget, px)    ' eigene Textgröße (0 = Standard)
```

Ein **deaktiviertes** Widget wird in `muted_fg` gezeichnet und nimmt keine
Maus-/Tastatur-Eingaben an; im Editor bleibt es per `GUI_HIT_TEST` aber
selektierbar. Eigene Fonts:

```basic
DIM fnt AS INTEGER
fnt = LOADFONT("assets/Inter.ttf", 32)
DIM titel AS GUI_WIDGET
titel = GUI_LABEL(win, "Einstellungen", 20, 16)
GUI_SET_FONT(titel, fnt)
GUI_SET_FONT_SIZE(titel, 28)
```

### 6. Benannte Styles (Stylesheet)

Einen Style einmal definieren und auf viele Widgets anwenden — spart das
wiederholte `GUI_SET_COLOR`/`GUI_SET_FONT`:

```basic
GUI_STYLE_SET("primary", "bg", RGB(32, 80, 192))   ' props: bg/fg/border/accent/hover/pressed
GUI_STYLE_SET("primary", "fg", &HFFFFFF)            '        + font / font_size
GUI_STYLE_SET("primary", "font_size", 18)

GUI_APPLY_STYLE(okBtn, "primary")
GUI_APPLY_STYLE(saveBtn, "primary")
```

`GUI_APPLY_STYLE` überträgt die Style-Properties als Per-Widget-Overrides
(Farben) bzw. Font/Größe. Inkrementell erweiterbar; `GUI_RESET()` löscht auch
die Styles.

### 7. Stildatei: Regeln nach Art, Klasse, Name und Zustand

Ein benannter Stil wird **kopiert** -- wer ihn danach ändert, erreicht die
Widgets nicht mehr. Eine **Stildatei** sagt dagegen per Regel, wie Widgets
aussehen, und gilt, solange sie gesetzt ist: wie CSS in GTK, aber nur die
Teilmenge, die zur gui passt.

```basic
IMPORT "gui"
SCREEN(500, 260, "Stil", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Stil", 0, 0, 500, 260)
DIM ok AS GUI_WIDGET : ok = GUI_BUTTON(w, "Sichern", 20, 20, 120, 32)
DIM weg AS GUI_WIDGET : weg = GUI_BUTTON(w, "Löschen", 160, 20, 120, 32)
DIM name AS GUI_WIDGET : name = GUI_TEXTINPUT(w, 20, 70, 260, 30, "Name")
GUI_SET_NAME(ok, "sichern")
GUI_ADD_CLASS(weg, "gefahr")
GUI_STYLESHEET("button { radius: 8 }" + CHR$(10) + "button.gefahr { bg: #C0392B; fg: #FFFFFF }" + CHR$(10) + "button.gefahr:hover { bg: #E74C3C }" + CHR$(10) + "#sichern { bg: accent; stil: fett }" + CHR$(10) + "textinput:focus { border: #E0A030 }")
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    CLS(0)
    GUI_DRAW()
    FLIP()
WEND
```

```text
/* thema.dhstil -- mit GUI_STYLESHEET_LOAD("thema.dhstil") */
button               { radius: 6 }
button.gefahr:hover  { bg: #E74C3C }
textinput:focus      { border: accent }
#titel               { groesse: 20; stil: fett }
checkbox:checked     { accent: #2E9E5B }
.karte               { schatten: 0 4 10; abstand: 8 16; randbreite: 2 }
```

**Selektoren:** eine Art (die Namen aus der `.dhform`: `button`, `label`,
`textinput`, `listbox`, `checkbox` ...; `*` = jede), Klassen `.name`
(`GUI_ADD_CLASS`; die Knopfart aus `GUI_BUTTON_VARIANT` zählt als Klasse,
`.gefahr` trifft also auch einen Gefahr-Knopf), ein Name `#name`
(`GUI_SET_NAME`) und Zustände: `:hover`, `:focus`, `:active` (gedrückt),
`:disabled`, `:checked`. Mehrere Selektoren für eine Regel trennt ein Komma.

**Nachfahren:** vor dem Widget dürfen Behälter stehen, durch Leerraum
getrennt (irgendwo darüber) oder durch `>` (direkt darüber):
`panel.leiste button`, `layout > button`, `groupbox#kopf label`. Ein Behälter
ist das Layout, in dem ein Widget steht, sonst das Reiterwerk, Akkordeon
oder der Assistent mit seiner Seite, sonst das rollende Panel
(`GUI_PANEL_ADD`) -- und ganz oben das Fenster, das nur als Vorfahre
vorkommt: `window#einstellungen button` (Name per `GUI_WINDOW_SET_NAME`).
Ein Zustand steht nur am letzten Teil (`panel:hover button` ist ein
Fehler). Jeder Teil zählt zum Gewicht wie ein eigener Selektor; ändert sich
eine Klasse weiter oben oder zieht ein Widget um, gilt die neue Regel im
nächsten Bild.

**Eigenschaften:** `bg`, `fg`, `border`, `accent` (Farbe als `#RGB`,
`#RRGGBB`, `#AARRGGBB` oder als Name aus dem Thema wie `accent`,
`text_fg`, `widget_bg` -- dann folgt sie einem Themenwechsel), `radius`
(Eckenrundung 0..64), `groesse` (Schriftgröße 4..200) und `stil` (wie bei
`GUI_SET_FONT_STYLE`: `fett`, `kursiv`, `unterstrichen` ...). Deutsche und
englische Namen gehen (`hintergrund`, `background`, `rundung`, `size`).
Kommentare stehen in `/* ... */` oder hinter `//`.

**Form je Widget:** `abstand` (Innenabstand, eine Zahl oder senkrecht und
waagerecht, 0..40 -- ein Knopf nach Inhalt ist dann genau Text plus Abstand
groß, im Textfeld rückt der Text um den waagerechten Abstand ein; eine
Beschriftung rückt ihren Text ein und misst sich größer, bei Kästchen,
Radio und Kippschalter ist der waagerechte Abstand die Lücke vor dem Text,
eine Listen- oder Klapplistenzeile ist Schrift plus zweimal der senkrechte
Abstand hoch, Klappliste, Drehfeld und Kachel rücken ein; Baum, Tabelle
und Textbereich behalten ihre eigenen Abstände),
`randbreite` (0..8, 0 = kein Rand), `schatten` (eine Zahl = Weichheit, oder
`dx dy weich [farbe]`, ohne Farbe ein halbdurchsichtiges Schwarz),
`verlauf` (0..64), `glanz` (0..1 oder in Prozent, `30%`) und `fase` (0 oder 1) statt der
Metriken `gradient`, `gloss`, `bevel`, und `uebergang` (ms, 0..2000) statt
der Metrik gleichen Namens -- auch je Farbe: `uebergang: 120, bg 400,
border 0` (eine nackte Zahl gilt für alles, `bg`/`fg`/`border`/`accent` mit
Zahl nur für diese Farbe; das gilt für die Zustandsfarben der Stildatei und
die Grundfarbe eines Knopfs, die Hover-Aufhellung des Themas folgt der
Dauer des Widgets); englisch `padding`, `border-width`, `shadow`,
`transition`. Sie gelten nur in Regeln ohne `:hover`,
`:focus`, `:active` oder `:disabled` -- eine Form, die beim Überfahren
springt, wäre ein Wackeln; die Stildatei sagt das als Fehler.

**Vorrang** wie in CSS: ein Name zählt 100, eine Klasse oder ein Zustand 10,
eine Art 1; bei gleichem Gewicht gewinnt die spätere Regel. `GUI_SET_COLOR`
am Widget schlägt jede Regel, eine Regel schlägt das Thema.

**Zustände blenden:** `:hover`, `:focus` und `:active` kommen über die
Übergänge des Widgets (Metrik `uebergang`), eine Hover-Farbe blendet also
ein, statt zu springen. Ein Fokusrahmen aus der Stildatei
(`textinput:focus { border: ... }`) ersetzt den Rahmen in der Akzentfarbe;
ein gesperrter Knopf mit eigener `:disabled`-Farbe wird nicht zusätzlich
gedämpft.

**Ein Fehler in der Datei ist eine Meldung mit Zeile** (unbekannte
Eigenschaft, krumme Farbe, unbekannte Art) -- nichts wird still übergangen,
sonst suchte man ihn im Programm. Name und Klassen stehen in der `.dhform`
(`name`, `klassen`). `GUI_GET_COLOR` sagt, welche Farbe gerade gilt.

**Regeln nach Zeit und Datum.** Vor einer Regel darf eine Bedingung
stehen; dann gilt sie nur zu dieser Zeit:

```
@zeit 20:00-06:00 button { bg: #22252E }            /* nachts gedaempft */
@datum 12-01..12-26 #titel { fg: #E74C3C }           /* Advent */
@datum 12-31 @zeit 18:00-24:00 button { effekt: funken }
```

`@zeit von-bis` (bis ausschließlich) und `@datum MM-TT..MM-TT` (bis
einschließlich, ein einzelner Tag ohne `..`) dürfen über Mitternacht bzw.
den Jahreswechsel reichen; mehrere Bedingungen gelten zusammen. Die gui
fragt die Ortszeit je Bild und löst neu auf, sobald eine Bedingung
umschlägt -- ein laufendes Programm wechselt um 20:00 von selbst ins
Nachtaussehen. `GUI_STYLESHEET_CLOCK("12-24 21:00")` hält die Uhr fest, um
es vorab anzusehen.

**Regeln nach der Lage.** Ebenso vor einer Regel, auch zusammen mit
`@zeit`:

```
@breite < 600 button { groesse: 12; abstand: 4 }     /* schmales Fenster */
@hoehe <= 400 #bild { groesse: 10 }
@dunkel #logo { bild: logo_hell.png }
@hell #logo { bild: logo_dunkel.png }
@hochkontrast button { border: #FFFF00; fg: #FFFFFF; bg: #000000 }
@rtl #zurueck { bild: pfeil_rechts.png }
```

| Bedingung | gilt, wenn |
|---|---|
| `@breite < n`, `<=`, `>`, `>=` | das Fenster des Widgets so breit ist (logische Punkte, wie `GUI_WINDOW_GET_W`) |
| `@hoehe < n` … | dasselbe für die Höhe |
| `@dunkel` / `@hell` | das Thema der gui dunkel bzw. hell ist (Leuchtdichte von `win_bg`; `GUI_THEME_PRESET`, `GUI_SYSTEM_DARK`) |
| `@hochkontrast` | hoher Kontrast gilt: wie das System (Windows, macOS, GNOME), `GUI_SET_CONTRAST` überstimmt |
| `@rtl` / `@ltr` | das Fenster gespiegelt ist bzw. nicht (`GUI_WINDOW_RTL`) |

Jedes Fenster hat seine eigene Lage: ein schmales Nebenfenster nimmt die
Regel für schmale Fenster, das breite Hauptfenster daneben nicht. Wird
ein Fenster schmal oder das Thema dunkel, löst die gui im nächsten
`GUI_UPDATE` neu auf. Der Inspektor zeigt eine Regel mit Bedingung nur,
solange sie gilt.

| Befehl | Ergebnis | Wirkung |
|---|---|---|
| `GUI_SET_CONTRAST(mode$)` | — | `"system"` (Vorgabe): wie das Betriebssystem; `"hoch"`: `@hochkontrast` gilt immer; `"normal"`: nie |
| `GUI_HIGH_CONTRAST()` | BOOLEAN | gilt gerade hoher Kontrast? |
| `GUI_SYSTEM_HIGH_CONTRAST()` | BOOLEAN | will das System hohen Kontrast? (`DHRT_SYSTEM_HIGH_CONTRAST=1` legt die Antwort fest) |

### 8. Eigene Formen, Bildhäute und Animationen

Ein Knopf muss kein Rechteck sein. Die Stildatei kennt dafür drei
Eigenschaften mehr, dazu kommen vier Befehle:

| Eigenschaft / Befehl | Wirkung |
|---|---|
| `form: rechteck \| pille \| kreis \| raute \| bild` | Form eines Knopfs -- für das Zeichnen **und** den Treffer: ein Klick neben dem Kreis trifft nicht. `bild` nimmt die Deckkraft der Bildhaut (durchsichtig = daneben), so wird jede Form möglich. Nur in Regeln ohne Zustand |
| `bild: datei.png` / `bildrand: 12` | Bildhaut: statt Fläche und Rand zeichnet der Knopf das Bild, `bildrand` als 9-Slice (Ecken bleiben, die Mitte wächst mit); Sinnbild und Text liegen darüber. Ein animiertes GIF läuft ab (mit seinen Bilddauern, ohne Ende; bei `form: bild` trifft das Bild, das gerade zu sehen ist). Auch je Zustand (`:hover`, `:active`, `:disabled`, `:checked`) |
| `bild: figur.png 8 12fps` | Bildfolge aus einem Atlas: 8 gleich breite Bilder nebeneinander, 12 je Sekunde (Vorgabe 12, 1..120), ohne Ende -- wie ein animiertes GIF, auch für `form: bild`. Ein Pfad mit Leerzeichen steht in Anführungszeichen. Bildhäute gelten für Knöpfe und für **Kästchen, Optionen und Schalter** (dort statt des Kennzeichens, die Beschriftung daneben), je Zustand: `checkbox:checked { bild: an.png }` |
| `griff: knopf.png` | Regler mit Haut: `bild` ist die Rinne (über das ganze Rechteck, mit `bildrand` als 9-Slice), `griff` der Griff -- quadratisch, so hoch (beim senkrechten Regler so breit) wie der Regler, an der Stelle des Werts. Fehlt eine der beiden Häute, kommt dort die gewohnte Form. Auch je Zustand (`slider:active { griff: gedrueckt.png }`) und als Bildfolge |
| `@ablauf name { 0%: x 0; 50%: y -8, drehen 10; 100%: groesse 1.1 }` | ein eigener Ablauf: Schlüsselbilder mit `x`, `y` (Punkte), `drehen` (Grad) und `groesse` (Maßstab), dazwischen gerade verbunden; fehlt 0 % oder 100 %, ruht es dort. Danach gilt der Name wie eine eingebaute Art: `animation: name 800ms`, `GUI_ANIMATE(wdg, "name")`; er darf vor oder nach der Regel stehen, die ihn nennt |
| `@ablauf name { 50%: deckkraft 0.3, farbe #FF8080 }` | Deckkraft (0..1) und Farbton (`#RRGGBB`, weiß = keiner) in einem Ablauf -- dazu die eingebaute Art `blinken` (Deckkraft 1 → 0,35 → 1). Das Widget kommt dafür in eine eigene Schicht, die mit Deckkraft und Ton aufgelegt wird -- auf der Hauptfläche (auch mit POSTFX), in echten Fenstern und in Renderzielen |
| `animation: puls \| wackeln \| schweben \| huepfen \| drehen \| blinken [Dauer] [einmal \| immer \| Anzahl]` | das ganze Widget bewegt sich um seine Mitte; die Dauer als `600ms` oder `0.6s`, eine Anzahl als `3x` (eine nackte Zahl ist ein Fehler -- bis 2026.54 war sie die Anzahl); auch je Zustand: `button:hover { animation: puls }` pulsiert nur beim Überfahren |
| `GUI_SET_SHAPE(button, form$)` / `GUI_GET_SHAPE$(button)` | eigene Form setzen (`""` = wieder die Stildatei) bzw. die Form, die gilt (englisch: `rectangle`, `pill`, `circle`, `diamond`, `image`) |
| `GUI_ANIMATE(widget, kind$ [, duration_ms [, count]])` | eine Animation starten -- etwa einmal wackeln bei falscher Eingabe; `count` 0 = ohne Ende (Vorgabe 1), `kind$` `""` hält an |
| `GUI_ANIMATING(widget)` | läuft gerade eine Animation? |
| `gleiten: 200` | weiche Layout-Übergänge (Dauer in ms, 0..2000, auch `200ms` oder `0.2s` wie jede Dauer der Stildatei): ändern sich Lage oder Größe (Layout, `GUI_SET_BOUNDS`, Fenstergröße), gleitet das Bild vom alten zum neuen Rechteck, langsam auslaufend; ein Widget, das sichtbar wird, wächst auf. Der Treffer steht sofort am Ziel. Nur in Regeln ohne Zustand; `* { gleiten: 200 }` gilt für die ganze Anwendung |
| `GUI_GLIDING(widget)` | gleitet das Widget gerade? |
| `unschaerfe: 12` | Glas: was hinter dem Widget gezeichnet ist (ein Bild, eine Karte, andere Widgets), liegt unscharf darunter (Radius 0..40); eine Fläche mit Deckkraft scheint durch: `panel.glas { unschaerfe: 12; bg: #60FFFFFF; radius: 14 }`. Wirkt auf der Hauptfläche, in echten Fenstern und in Renderzielen. Nur in Regeln ohne Zustand |
| `farbverlauf: #FF6B6B #845EC2 #2C73D2 45 wandert 6s` | Farbverlauf statt der einen Grundfarbe: 2 bis 6 Farben (auch Namen des Themas), dann wahlweise der Winkel in Grad (0 = nach rechts, 90 = nach unten, 45 = schräg nach rechts unten) und `wandert [Dauer]` -- dann laufen die Farben im Kreis (die letzte geht wieder in die erste über) und wandern ohne Naht in Richtung des Winkels, eine Runde in der Dauer (`ms` oder `s`, 500 ms bis 60 s, Vorgabe 6 s). Für Panels, Karten, Knöpfe (auch `form: pille` und `kreis`) und jede andere Fläche des Widgets; Rundung, Glanz und Rand kommen darüber. Die Schrift eines Knopfs wählt die gui nach allen Farben des Verlaufs (die, die an seiner ungünstigsten Stelle besser lesbar ist), und `GUI_A11Y_CHECK$` misst gegen diese Stelle. Mit `GUI_SET_MOTION("aus")` steht er; ein wandernder meldet im Leerlauf, dass er jedes Bild braucht. `farbverlauf: aus` nimmt einen geerbten zurück. Nur in Regeln ohne Zustand |
| `nebel: 12%` / `nebel: 12% #73F2D9` / `nebel: aus` | Drachenhauch-Nebel: weiche Schwaden ziehen über die Fläche (über der Grundfarbe, unter Rand und Schrift), Stärke 0..40 %, Farbe sonst die des Themas (`nebel`). Er liegt in Bildschirmlage und zieht darum ohne Naht über benachbarte Flächen. Seine Uhr läuft nur, solange Bilder gezeichnet werden: im Leerlauf steht er (er fordert kein Bild an) und springt beim Aufwachen nicht; mit `GUI_SET_MOTION("aus")` steht er ganz. Für den Fenstergrund die Metrik `nebel`. Nur in Regeln ohne Zustand |

```basic
IMPORT "gui"
SCREEN(600, 260, "Spielmenue", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Menue", 10, 10, 580, 240)
DIM start AS GUI_WIDGET : start = GUI_BUTTON(w, "Start", 20, 20, 160, 50)
DIM ende AS GUI_WIDGET : ende = GUI_BUTTON(w, "Ende", 220, 20, 80, 80)
DIM name AS GUI_WIDGET : name = GUI_TEXTINPUT(w, 20, 120, 280, 30, "Name")
GUI_ADD_CLASS(start, "menue")
GUI_SET_NAME(ende, "ende")
GUI_STYLESHEET("button.menue { form: pille; bg: #2E9E5B }" + CHR$(10) + "button.menue:hover { animation: puls 700ms }" + CHR$(10) + "#ende { form: kreis; bg: #C0392B }")
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(start) AND GUI_TEXT(name) = "" THEN GUI_ANIMATE(name, "wackeln", 300)
    CLS(&H202830) : GUI_DRAW() : FLIP()
WEND
```

Eine Animation verschiebt, dreht oder vergrößert nur das Bild des Widgets;
seine Lage und sein Treffer bleiben, wo sie sind. Die Zeit läuft mit
`DELTA()` (ohne Fenster unter `DHRT_FRAMES` fest 1/60 s je Bild). Bildhäute
lädt die gui beim ersten Gebrauch, relativ zum Programm; alle GIFs laufen
mit derselben Uhr.

### 9. Inspektor, Stildatei live und ruhige Bewegung

Drei Hilfen fürs Gestalten und für die Barrierefreiheit:

| Befehl | Rückgabe | Wirkung |
|---|---|---|
| `GUI_INSPECTOR([on])` | BOOLEAN ohne Argument | Inspektor zeigen (`TRUE`) oder schließen; ohne Argument: ist er offen? |
| `GUI_INSPECTOR_SELECTED()` | GUI_WIDGET | das Widget, das im Inspektor gewählt ist, -1 = keins |
| `GUI_INSPECT$(widget)` | STRING | was der Inspektor über ein Widget zeigt: Art, Name, Klassen, Lage, Zustand, Form, die passenden Regeln der Stildatei mit Zeile und was je Zustand gilt |
| `GUI_STATE$()` | STRING | der Zustand aller sichtbaren Fenster als Text: je Widget mit Zustand eine Zeile (Texte, Haken, Werte, Auswahl, Zeilen einer Tabelle, Titel und Beschreibung einer Kachel; am Ende die letzte Ansage an den Bildschirmleser) -- die Erwartung, die `dhrt aufnehmen` schreibt ([werkzeuge.md](werkzeuge.md#dhrt-aufnehmen--bedienung-als-prüffall)) |
| `GUI_SET_MOTION(mode$)` | — | `"system"` (Vorgabe): wie das Betriebssystem; `"an"`: Animationen immer; `"aus"`: nie |
| `GUI_GET_MOTION_MODE$()` | STRING | der Modus aus `GUI_SET_MOTION`: `"system"`, `"on"` oder `"off"` (`GUI_GET_MOTION` sagt dagegen, ob gerade bewegt wird) |
| `GUI_GET_MOTION()` | BOOLEAN | spielt die gui gerade Bewegung ab? — bisher `GUI_MOTION` |

**Inspektor.** Wie die Entwicklerwerkzeuge eines Browsers: ist er offen,
umrandet er das Widget unter dem Zeiger und nennt Art, Name und Größe; ein
Klick wählt es -- der Klick erreicht das Widget **nicht** -- und eine Tafel
zeigt, was `GUI_INSPECT$` liefert. ESC schließt ihn. Mit der
Umgebungsvariablen `DHRT_INSPECTOR=1` öffnet und schließt **Strg+Umschalt+I**
ihn in jedem Programm, ohne dass es dafür eine Zeile braucht; ohne sie ist
die Taste frei für das Programm. In einem echten Fenster
(`GUI_WINDOW_NATIVE`) wählt er dessen Widgets, und die Tafel steht dort.

```
button #los .menue .standard
fenster "Haupt"  lage 20 30 120 40
zustand hover
form pille
stildatei thema.dhstil
  zeile 1: button
  zeile 3: button.menue
  zeile 5: #los:hover
  basis: bg #112233, radius 4, form pille
  hover: bg #445566, animation puls 700ms immer
```

**Stildatei live.** `GUI_STYLESHEET_LOAD("thema.dhstil", TRUE)` beobachtet
die Datei: jede halbe Sekunde (Uhr der gui) schaut die gui nach und
übernimmt sie, sobald sie sich geändert hat. Man ändert die Farben im
Editor, speichert -- und das laufende Programm sieht sofort anders aus. Ein
Fehler darin lässt die bisherige Stildatei gelten, erscheint als Toast im
obersten Fenster und steht in `GUI_STYLESHEET_ERROR$()`.

**Ruhige Bewegung.** Wer im Betriebssystem „Animationen reduzieren“
eingestellt hat (Windows: Animationseffekte aus; macOS: Bewegung
reduzieren; GNOME: Animationen aus), bekommt ruhige Programme: Animationen
aus Stildatei und `GUI_ANIMATE` stehen still, ein animiertes GIF zeigt sein
erstes Bild. `GUI_ANIMATING` läuft trotzdem ab wie sonst, ein Programm, das
auf das Ende wartet, wartet also nicht ewig. Farbübergänge bleiben, sie
bewegen nichts. `GUI_SET_MOTION` überstimmt das System, etwa für einen
eigenen Schalter in den Einstellungen.

### 10. Klänge und Funken

Eine Oberfläche, die man hört und die sich freut: zwei Eigenschaften der
Stildatei mehr und sechs Befehle.

| Eigenschaft / Befehl | Wirkung |
|---|---|
| `klang: klick \| tick \| ping \| plopp \| fehler \| erfolg \| datei.wav [NN%]` | ein Klang zum Anlass der Regel: **ohne Zustand beim Klick**, `:hover` beim Hineinfahren, `:active` beim Drücken, `:focus` beim Fokus. Eingebaute Klänge brauchen keine Datei; `NN%` ist die Lautstärke (0..100) |
| `effekt: funken \| konfetti \| sterne` | Teilchen zu denselben Anlässen, gezeichnet über allem |
| `GUI_SOUND(name$ [, volume = 1.0])` | einen Klang der gui spielen (dieselben Namen, Lautstärke 0..1 wie alle Ton-Befehle) |
| `GUI_SET_SOUNDS(on)` / `GUI_GET_SOUNDS()` | alle Klänge der gui an oder aus -- für einen Schalter „Töne“ in den Einstellungen — bisher `GUI_SOUNDS` |
| `GUI_SOUND_LOG$()` | die gewünschten Klänge seit dem letzten Aufruf, durch Komma getrennt, englisch (`click`, `pop` …) (auch ohne Soundkarte -- für Prüfungen) |
| `GUI_BURST(widget, kind$ [, count])` | Funken, Konfetti oder Sterne an einem Widget, etwa nach dem Speichern (`count` 1..500, ohne = passend zur Art) |
| `GUI_BURSTING()` | wie viele Teilchen gerade fliegen |

```basic
IMPORT "gui"
SCREEN(500, 240, "Fertig", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Fertig", 10, 10, 480, 220)
DIM ok AS GUI_WIDGET : ok = GUI_BUTTON(w, "Abschicken", 20, 20, 160, 44)
GUI_STYLESHEET("button { klang: klick }" + CHR$(10) + "button:hover { klang: tick 40% }")
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(ok) THEN
        GUI_BURST(ok, "konfetti")
        GUI_SOUND("erfolg")
    END IF
    CLS(&H202830) : GUI_DRAW() : FLIP()
WEND
```

Die gui spielt ihre Klänge über das Audio der Laufzeit; ohne Soundkarte
bleibt es still, ein Programm bricht daran nie ab. Teilchen gibt es nur,
solange Bewegung an ist ([Abschnitt 9](#9-inspektor-stildatei-live-und-ruhige-bewegung)):
wer „Animationen reduzieren“ gewählt hat, bekommt den Klang, aber kein
Konfetti.

### 11. Befehlspalette

Jedes Programm mit einer Menüleiste oder Werkzeugleiste hat eine
Befehlspalette, ohne eine Zeile dafür: **Strg+Umschalt+P** öffnet über dem
Fenster mit dem Fokus eine Suche über alle Einträge seiner Menüleiste (samt
Untermenüs, „Datei › Zuletzt › brief.txt“), seine Kontextmenüs und die
Knöpfe seiner Werkzeugleisten; in einem echten Fenster steht sie in diesem. Tippen filtert (ein Wortanfang zuerst, dann ein Treffer im
Wort, dann verstreute Buchstaben), Hoch/Runter wählt, Enter oder ein Klick
löst aus -- genau wie Maus und Kürzel, `GUI_CLICKED` und Rückrufe inklusive.
ESC oder ein Klick daneben schließt sie. Gesperrte Einträge fehlen, ein
Knopf, den schon ein Menü nennt, steht nur einmal da.

| Befehl | Rückgabe | Wirkung |
|---|---|---|
| `GUI_PALETTE_SET_OPEN(on)` | — | öffnen (`TRUE`) oder schließen — bisher `GUI_PALETTE(on)` |
| `GUI_PALETTE_IS_OPEN()` | BOOLEAN | ist sie offen? — bisher `GUI_PALETTE()` |
| `GUI_PALETTE_KEY(on)` | — | Strg+Umschalt+P an (Vorgabe) oder aus |
| `GUI_PALETTE_FILTER(text$)` | — | die Suche setzen (die Palette muss offen sein) |
| `GUI_PALETTE_ITEMS$()` | STRING | die passenden Einträge, je Zeile der Text und, wenn es eins gibt, TAB und Kürzel; der gewählte beginnt mit `>` |
| `GUI_PALETTE_ENTRIES()` | ARRAY OF STRING | dieselben Einträge als Feld |

Ein eigenes Kürzel geht vor: hat ein Menü des Programms selbst
Strg+Umschalt+P (wie die IDE mit ihrer eigenen Palette), löst es seinen
Eintrag aus, und die Palette bleibt zu. Solange sie offen ist, hat kein
Widget den Fokus -- eine Rücktaste kürzt die Suche, nicht den Text im Feld
darunter; danach kommt der Fokus zurück.

### 12. Selbst gezeichnete Widgets

Wenn keine Form und keine Haut reicht: `GUI_CUSTOM` ist ein Widget, das
das Programm selbst malt -- wie eine Zeichenfläche, mit `GUI_CANVAS_BEGIN`
/ `GUI_CANVAS_END` und `GUI_CANVAS_MOUSE` --, um das sich die gui aber wie
um jedes andere kümmert: Es bekommt den Fokus mit Tab (samt Fokusring),
einen Klick über Maus, Enter oder Leertaste (`GUI_CLICKED`), die Tasten des
Bildes und eine Rolle für den Bildschirmleser.

| Befehl | Rückgabe | Wirkung |
|---|---|---|
| `GUI_CUSTOM(win, x, y, w, h [, role$])` | GUI_WIDGET | ein selbst gezeichnetes Widget; `role$` = `"button"` (Vorgabe), `"checkbox"` (Haken über `GUI_SET_CHECKED`/`GUI_CHECKED`) oder `"slider"` (Wert über `GUI_SET_VALUE`/`GUI_VALUE`); den Namen für den Bildschirmleser setzt `GUI_SET_TEXT` |
| `GUI_CUSTOM_KEY(widget)` | INTEGER | die Taste, die es in diesem Bild bekam (Pfeile, Pos1/Ende, Bild auf/ab, Enter, Leertaste, Rück, Entf, ESC -- Codes wie `KEYHIT`), 0 = keine |
| `GUI_CUSTOM_TEXT$(widget)` | STRING | die Zeichen, die es in diesem Bild bekam |

```basic
IMPORT "gui"
SCREEN(420, 240, "Eigen", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Eigen", 10, 10, 400, 220)
DIM nacht AS GUI_WIDGET : nacht = GUI_CUSTOM(w, 20, 20, 160, 60, "checkbox")
GUI_SET_TEXT(nacht, "Nachtmodus")
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(nacht) THEN GUI_SET_CHECKED(nacht, NOT GUI_CHECKED(nacht))
    CLS(&H202830)
    GUI_DRAW()
    GUI_CANVAS_BEGIN(nacht)
    DIM x AS INTEGER : x = GUI_CANVAS_SCREEN_X(nacht)
    DIM y AS INTEGER : y = GUI_CANVAS_SCREEN_Y(nacht)
    BOX(x, y, x + 158, y + 58, IIF(GUI_CHECKED(nacht), &H203060, &HE0C060))
    TEXT(x + 10, y + 20, IIF(GUI_CHECKED(nacht), "Mond", "Sonne"), WHITE)
    GUI_CANVAS_END()
    FLIP()
WEND
```

Tasten und Zeichen kommen nur, solange das Widget den Fokus hat; sie gelten
genau ein Bild, wie `GUI_CLICKED`.

### 13. Schlafen, solange nichts passiert

Eine Anwendung zeichnet sonst jedes Bild neu, auch wenn niemand etwas tut
-- am Laptop kostet das Akku. Mit `WINDOW_WAIT_EVENTS(sekunden)` schläft
`FLIP`, bis eine Eingabe kommt, höchstens so lange. Die gui weiß dabei
selbst, wann sie das nächste Bild braucht, und weckt das Programm
rechtzeitig: zum Umschlagen der Schreibmarke, wenn ein Hilfetext fällig
ist, ein Toast geht, ein Dateibaum auffrischt oder eine Regel der
Stildatei nach Uhrzeit umschlägt. Animationen, Übergänge, Funken und der
Lichtstreif bekommen jedes Bild. Nach einer Eingabe
läuft es 0,35 s ohne Warten nach, solange eine Maustaste gedrückt ist
auch.

| Befehl | Ergebnis | Wirkung |
|---|---|---|
| `GUI_NEXT_FRAME()` | FLOAT | in wie vielen Sekunden die gui das nächste Bild braucht (nach `GUI_DRAW`, vor `FLIP`); 0 = sofort, -1 = erst bei einer Eingabe |

```basic
IMPORT "gui"
SCREEN(420, 200, "Ruhig", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Ruhig", 10, 10, 400, 180)
DIM name AS GUI_WIDGET : name = GUI_TEXTINPUT(w, 20, 20, 240, 28, "Name")
' Ohne Eingabe hoechstens einmal je Sekunde ein Bild statt sechzig.
WINDOW_WAIT_EVENTS(1)
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    CLS(&H202830)
    GUI_DRAW()
    FLIP()
WEND
```

Was das Programm selbst nach der Uhr tut (eine eigene Animation, Daten aus
einem Prozess oder dem Netz lesen), weckt nur seine eigene Grenze: dann
`WINDOW_WAIT_EVENTS` kürzer setzen oder für diese Zeit mit `0` ausschalten.
IDE und Studio schlafen so, solange kein Programm läuft; ein Programm aus
dem Studio mit `Self.Leerlauf = TRUE` in `App.Geoeffnet` (Timer wecken es
rechtzeitig).

## Callbacks: GUI_ON_CLICK

Neben dem Polling (`IF GUI_CLICKED(b) THEN ...`) kannst du eine Drachenhauch-
FUNCTION/SUB als **Callback** registrieren, die automatisch beim Klick
aufgerufen wird:

```basic
SUB on_start()
    PRINT "Start gedrueckt!"
END SUB

DIM ok AS GUI_WIDGET
ok = GUI_BUTTON(win, "Start", 20, 150, 110, 32)
GUI_ON_CLICK(ok, on_start)        ' on_start ist eine FUNCREF
```

- Der Handler ist **parameterlos** (Zustand fragst du drin per `GUI_CHECKED`/
  `GUI_TEXT`/… ab). Er läuft wie eine normale Funktion — sieht Parameter und
  Globals, aber keine Locals des umgebenden Scopes (FUNCREF-Regel).
- **Eine Methode geht auch** — `GUI_ON_CLICK(ok, spieler.start)` bindet den
  Handler an die Instanz `spieler`, und `Self` zeigt darin auf sie. Das ist der
  Weg, wenn der Handler Zustand braucht: statt einer globalen Variablen plus
  freier `SUB` trägt der Rückruf sein Objekt selbst mit.

  ```basic
  CLASS Spiel
      DIM punkte AS INTEGER
      SUB start()
          Self.punkte = 0
      END SUB
  END CLASS

  DIM spiel AS Spiel
  spiel = NEW Spiel()
  GUI_ON_CLICK(ok, spiel.start)
  ```

  **Grenze:** ein so gebundener Handler wird von `GUI_SAVE`/`GUI_TO_JSON`
  **nicht** mitgeschrieben. Beim Laden gäbe es die Instanz nicht, und nur den
  Methodennamen zu speichern wäre irreführend — er würde als freie Funktion
  gedeutet. Formulare, die als `.dhform` überleben sollen,
  brauchen also weiterhin freie Handler-Funktionen.
- Funktioniert für **Buttons** (Klick = Press+Release auf dem Knopf) und
  **Checkboxen** (bei jedem Toggle).
- Die Callbacks werden **am Ende von `GUI_UPDATE()`** aufgerufen (nachdem alle
  Events des Frames verarbeitet sind). Während eines Callbacks ausgelöste
  weitere Events feuern erst im nächsten Frame — keine Re-Entrancy-Schleife.
- Polling und Callback schließen sich nicht aus; beides ist gleichzeitig nutzbar.
- `GUI_ON_CLICK(widget, NIL)` entfernt den Callback wieder.

Intern überbrückt `GUI_ON_CLICK` die Builtin→VM-Grenze (eine FUNCREF aus einem
Built-in heraus aufrufen) — nativ in `dhrt`.

### GUI_ON_CHANGE (Wertänderung)

`GUI_ON_CHANGE(widget, funcref)` ruft den Handler auf, wenn sich der **Wert**
eines Widgets ändert:

- **Slider** — während des Ziehens, bei jeder tatsächlichen Wertänderung
- **TextInput** — beim Tippen/Löschen (Textänderung)
- **Checkbox** — beim Toggle (zusätzlich zu `GUI_ON_CLICK`)

```basic
SUB vol_changed()
    PRINT "Lautstaerke: " + STR$(INT(GUI_VALUE(vol) * 100.0))
END SUB

vol = GUI_SLIDER(win, 20, 44, 240, 0.0, 1.0, 0.5)
GUI_ON_CHANGE(vol, vol_changed)
```

Gleiche Regeln wie `GUI_ON_CLICK`: parameterloser Handler, am Ende von
`GUI_UPDATE()` aufgerufen, `NIL` entfernt ihn. Nur für `slider`, `textinput`
und `checkbox` zulässig (sonst Fehler).

## Booleans

`GUI_CLICKED`/`GUI_CHECKED`/`GUI_HOVERED` liefern echte BOOLEANs — sie
funktionieren in Bedingungen (`IF GUI_CLICKED(b) THEN ...`) und lassen sich
direkt drucken:

```basic
DIM r AS BOOLEAN
r = GUI_CHECKED(snd)
PRINT r                   ' TRUE / FALSE
PRINT GUI_CHECKED(snd)    ' dasselbe
```

## GUI_RESET

```basic
GUI_RESET()
```

Löscht alle Fenster und Widgets — sinnvoll beim Wechsel des Menü-Screens.
Achtung: vorher geholte `GUI_WINDOW`/`GUI_WIDGET`-Referenzen zeigen danach auf
nicht mehr verwaltete Objekte.

## Laufzeit-Manipulation (Geometrie / Lifecycle / Hit-Test)

Widgets und Fenster lassen sich nach dem Anlegen zur Laufzeit verändern — die
Basis für **dynamische UIs** und einen **WYSIWYG-Editor**. Handles bleiben dabei
stabil (Löschen markiert nur als „tot", verschiebt keine Indizes).

| Builtin | Wirkung |
|---|---|
| `GUI_SET_BOUNDS(widget, x, y, w, h)` | Widget verschieben/skalieren (fenster-relativ) |
| `GUI_GET_X/Y/W/H(widget)` → INTEGER | aktuelle Maße lesen |
| `GUI_SET_VISIBLE(widget, on)` / `GUI_GET_VISIBLE(widget)` → BOOLEAN | ein-/ausblenden (unsichtbar = nicht gezeichnet, nicht interaktiv) — bisher `GUI_VISIBLE` |
| `GUI_SHOWN(widget)` → BOOLEAN | ist es jetzt zu sehen? Zählt anders als `GUI_VISIBLE` auch das Fenster und verdeckte Reiterseiten (Fenster und Reiterwerk) mit -- eine Zeichenfläche auf einer Seite im Hintergrund zeichnet damit nicht |
| `GUI_WIDGET_FREE(widget)` | Widget entfernen (Handle wird ungültig, andere bleiben gültig) — bisher `GUI_DESTROY` |
| `GUI_KIND(widget)` → STRING | `"button"`/`"label"`/`"checkbox"`/`"slider"`/`"textinput"`/`"panel"`/`"table"` |
| `GUI_FOCUS(widget)` | Tastatur-Fokus setzen (z.B. auf ein TextInput); `GUI_FOCUS(-1)` gibt ihn frei, die Tasten gehören dann dem Programm |
| `GUI_FOCUSED()` → GUI_WIDGET | welches Widget hat den Tastatur-Fokus? (`-1` = keins) |
| `GUI_SCALE(factor)` | Anzeige-Maßstab (0.5–4.0), **vor** dem ersten Fenster |
| `GUI_GET_SCALE()` → FLOAT | aktueller Maßstab — bisher `GUI_SCALE_GET` |
| `GUI_HIT_TEST(x, y)` → GUI_WIDGET | oberstes Widget am Bildschirmpunkt, oder `-1` (Selektion im Editor) |
| `GUI_WINDOW_AT(x, y)` → GUI_WINDOW | oberstes sichtbares Fenster am Bildschirmpunkt, oder `-1` -- wer das Mausrad selbst auswertet, fragt hier, ob seine Fläche gerade oben liegt |
| `GUI_WINDOW_SET_BOUNDS(win, x, y, w, h)` / `GUI_WINDOW_GET_X/Y/W/H(win)` | Fenster bewegen/skalieren/lesen |
| `GUI_WINDOW_FREE(win)` | Fenster + Inhalt entfernen — bisher `GUI_WINDOW_DESTROY` |
| `GUI_WINDOW_WIDGET_COUNT(win)` → INTEGER | Anzahl lebender Widgets |
| `GUI_WINDOW_WIDGET(win, n)` → GUI_WIDGET | n-tes lebendes Widget (Enumeration/Serialisierung), oder `-1` |

```basic
' Editor-Idee: Klick wählt das Widget unter der Maus aus, Ziehen verschiebt es.
DIM sel AS GUI_WIDGET
sel = GUI_HIT_TEST(MOUSEX(), MOUSEY())
IF sel <> -1 THEN
    GUI_SET_BOUNDS(sel, MOUSEX() - win_x, MOUSEY() - win_y - 22, GUI_GET_W(sel), GUI_GET_H(sel))
END IF

' Alle Widgets eines Fensters durchgehen (z.B. zum Speichern):
DIM i AS INTEGER
FOR i = 0 TO GUI_WINDOW_WIDGET_COUNT(win) - 1
    DIM wdg AS GUI_WIDGET
    wdg = GUI_WINDOW_WIDGET(win, i)
    PRINT GUI_KIND(wdg), GUI_GET_X(wdg), GUI_GET_Y(wdg)
NEXT
```

## Serialisierung (Layout als JSON)

Ein Fenster lässt sich mitsamt seiner Widgets als JSON speichern und wieder
laden — das **schließt den Kreis zwischen einem (WYSIWYG-)Editor und der
Laufzeit**: der Editor schreibt JSON, die App lädt es (wie `ATLAS_LOAD`/
`TILED_LOAD`). Erhalten bleiben Maße, Texte, Zustände (checked/value), Farb-
Overrides, Fenster-Flags und Tabellen-Daten. Zerstörte Widgets werden nicht
mitgespeichert.

| Builtin | Wirkung |
|---|---|
| `GUI_SAVE(win, path$)` | Fenster als JSON-Datei speichern |
| `GUI_LOAD(path$)` → GUI_WINDOW | JSON-Datei laden, neues Fenster, Handle zurück |
| `GUI_TO_JSON(win)` → STRING | Fenster als JSON-String (für Netzwerk/Embedding/`json`-Modul) |
| `GUI_FROM_JSON(json$)` → GUI_WINDOW | aus JSON-String ein Fenster bauen |

```basic
' Design speichern ...
GUI_SAVE(win, "forms/login.json")

' ... und in der App wieder aufbauen:
DIM win AS GUI_WINDOW
win = GUI_LOAD("forms/login.json")
' Callbacks/Handler werden NICHT mitgeladen -> hier neu verdrahten
' (FUNCREF = blanker Funktionsname):
GUI_ON_CLICK(GUI_WINDOW_WIDGET(win, 0), on_login)
```

> Hinweis: `GUI_ON_CLICK`/`ON_CHANGE` speichern den Funktions**namen** mit; beim
> Laden in einem anderen Programm muss die Funktion existieren. Für portable
> Designs die Handler nach dem Laden per Enumeration (`GUI_WINDOW_WIDGET`) setzen.

### Formular-Workflow (Xojo-Stil)

Weil das `.dhform` pro Control den **Namen seines Event-Handlers** mitspeichert
(`on_click` / `on_change`) und `GUI_UPDATE` ausgelöste Handler **automatisch per
Name aufruft**, ergibt sich der Xojo-Ablauf von selbst: Formular laden, nur die
Handler ausfüllen — kein manuelles Verdrahten.

```basic
IMPORT "gui"
SCREEN(800, 480, "App", 1)

DIM frm AS GUI_WINDOW
frm = GUI_LOAD("forms/settings.dhform")   ' Controls + Handler-Namen

SUB on_save()                              ' du schreibst NUR die Handler ...
    PRINT "Speichern geklickt"
END SUB

WHILE NOT QUITREQUESTED()
    GUI_UPDATE()                           ' ... GUI_UPDATE ruft on_save automatisch
    CLS(0) : GUI_DRAW() : FLIP()
WEND
```

Vollständiges Beispiel (Formular `examples/forms/settings.dhform` +
[examples/105_form_runner.dh](../examples/105_form_runner.dh)): ein
Einstellungs-Dialog mit TextInput, Checkbox, Slider, Dropdown und zwei Buttons,
dessen Handler die Control-Werte auslesen. Das `.dhform` lässt sich von Hand
schreiben **oder** (künftig) von einem visuellen Designer erzeugen — beides
ergibt dieselbe JSON.

## Vollständiges Beispiel

Siehe [examples/45_gui.dh](../examples/45_gui.dh): Fenster mit Slider (live ins
Label gespiegelt), Checkbox, Textfeld und Start-Button — verschiebbar und
schließbar.

**Alles auf einmal, als Rundgang:**
[examples/222_gui_gesamtschau.dh](../examples/222_gui_gesamtschau.dh) --
zehn Stationen über einem bewegten Hintergrund: Glas, Formen und
Animationen aus der Stildatei, Farb-Emoji und Schriften der Welt, eine
Tabelle mit einer Million Zeilen, die Stildatei zum Ändern, Werkzeuge
(Palette, Inspektor, echtes Fenster) und die Prüfung der
Barrierefreiheit. Oben schalten Thema, rechts nach links, Bewegung, Töne,
Sparsam und Kontrast die ganze Oberfläche um.

**22 Widget-Arten in einer Anwendung:**
[examples/156_gui_alle_widgets.dh](../examples/156_gui_alle_widgets.dh) —
Vollbild, randloses Fenster (die Form *ist* der Bildschirm), Menüleiste,
Werkzeugleiste, Kontextmenü und drei Reiter. Kein Schaukasten: jedes Widget
hat eine Aufgabe. Der Baum filtert die Tabelle, eine Tabellenzeile füllt den
Editor, „Übernehmen" schreibt zurück; auf dem zweiten Reiter formen
Drehknöpfe, Schieber, Radios und Schalter live die Kurve auf der
Zeichenfläche, die Liste lädt Voreinstellungen; der dritte Reiter führt
Kennzahlen aus den echten Daten mit. Über das Menü lassen sich alle vier
Themen umschalten.

## Limitationen (Stand jetzt)

- **Events**: Polling (`GUI_CLICKED` …) **und** FUNCREF-Callbacks
  (`GUI_ON_CLICK` für Buttons/Checkboxen, `GUI_ON_CHANGE` für Slider/TextInput/
  Checkbox) werden unterstützt.
- **Immediate-Mode-Fenster** (`UI_WINDOW_BEGIN/END` im `ui`-Modul) sind die
  geplante Alternative (Phase 4).
- **Koordinaten plus Anker**, dazu Automaß und Zeilen-/Spalten-/Rasterbehälter
  (`GUI_LAYOUT`); kein Constraint-System.
- **Ein Programm, ein OS-Fenster** -- es sei denn, ein gui-Fenster wird mit
  `GUI_WINDOW_NATIVE` zu einem echten (Windows und Linux; Abschnitt
  "Als echtes OS-Fenster"). Wie das gebaut ist:
  [entwurf-native-fenster.md](intern/entwurf-native-fenster.md), Weg E.
- **Laufzeit-Manipulation** (Verschieben/Skalieren/Löschen/Ein-/Ausblenden/
  Hit-Test/Enumeration) wird unterstützt — siehe Abschnitt oben.
- **Headless/grafisch**: `GUI_UPDATE`/`GUI_DRAW` brauchen einen aktiven
  `SCREEN`. Konstruktion, State, Geometrie und Hit-Test sind headless getestet
  (`tests/pruef/gui/gui_runtime.dhtest`).


## Plastischer Look: die Glas-Themen

> Zum Anschauen: [examples/155_gui_glas.dh](../examples/155_gui_glas.dh) —
> `f` schaltet dort zwischen flach und plastisch um, `g` legt eine eigene
> Grafik auf die Knöpfe.

`GUI_THEME_PRESET("glas_dunkel")` bzw. `"glas_hell"` schalten einen
gewölbten Look ein: senkrechter Verlauf auf jeder Fläche, Glanzkante über der
oberen Hälfte, feine Fase oben und unten.

Das steckt in vier **Metriken**, nicht in Farben — so ist ein Thema ein
kompletter Look statt mehrerer Dinge, die man von Hand kombinieren muss:

| Metrik | Bedeutung |
|---|---|
| `gradient` | Helligkeitsabstand oben/unten; 0 = flach |
| `gloss` | Stärke der Glanzkante, 0…100 |
| `bevel` | 1 = helle Linie oben, dunkle unten |
| `verlauf_hoehe` | ab dieser Höhe klingt beides aus; 0 = überall gleich |

Einzeln setzbar über `GUI_METRIC_SET`. Alle **bestehenden** Themen stehen
weiterhin auf 0 — schon geschriebene Programme sehen unverändert aus.

**Warum die vierte.** `gradient` ist ein fester Helligkeitsabstand, egal wie
hoch die Fläche ist. Ein Knopf von 28 Pixeln darf sich damit wölben; eine
Liste von 400 bekommt denselben Abstand über die ganze Höhe und sieht aus,
als läge ein Schatten darüber. `verlauf_hoehe` sagt, ab wann es weniger
wird: darüber nimmt die Stärke im Verhältnis ab, ein Fünftel bleibt stehen,
damit eine hohe Fläche nicht ganz nach Papier aussieht. Mit ihr werden auch
die **Fase** (mit dem Quadrat des Anteils) und der **Fokusring** um eine hohe
Fläche leiser -- eine helle Kante in voller Stärke über einer ganzen Leiste
und ein zweiter Rahmen um ein großes Code-Feld wirken unruhig. Ebenso der
**Rand eines Textbereichs im Fokus**: um eine hohe Fläche mischt sich der
Akzent mit der Randfarbe (mindestens 35 % Akzent); ein eigener Akzent am
Widget (`GUI_SET_COLOR(ta, "accent", …)`) gilt unverändert.
`GUI_METRIC_SET("verlauf_hoehe", 120)` ist ein guter Anfang für eine
Oberfläche mit großen Listen und Textfeldern.

**Ohne Stufen.** Jeder Verlauf (Flächen der gui, `GRADIENTV`/`GRADIENTH`)
wird Zeile für Zeile gegen eine eigene Schwelle gerundet (geordnete
Zitterung, die drei Kanäle gegeneinander versetzt). Vorher stand ein flacher
Verlauf über eine große Fläche als Bänder mit geraden Kanten da -- jede
Stufe nur eine von 256, aber das Auge verstärkt die Kanten. Die Enden sind
genau die genannten Farben, eine Fläche ohne Verlauf bleibt eine Farbe.

**Erhaben und versenkt.** Knöpfe, Panels und Auswahlfelder sind erhaben
(hell oben → dunkel unten, mit Glanz). Eingabefelder, Listen und der
Fortschritts-Trog sind versenkt: der Verlauf läuft andersherum und statt der
Glanzkante liegt ein Schatten unter dem oberen Rand. Ohne diesen Unterschied
sieht ein Eingabefeld aus wie ein Knopf, und die Oberfläche verliert ihre
Aussage darüber, was man anklickt und was man ausfüllt.

## Übergänge

Unter der Maus blendet ein Knopf in seine Hover-Farbe über, statt zu
springen, und beim Verlassen wieder zurück. Dasselbe gilt für Kacheln,
Kästchen, Radioknöpfe, Klapplisten, die Einträge der Werkzeugleiste, den
Fokusring und den Kippschalter, dessen Knopf anfährt und abbremst.

Ein **Akkordeon** klappt über dieselbe Dauer auf und zu: der Abschnitt
wächst, die Köpfe darunter rücken mit, das Dreieck dreht sich, und die
Inhalte gleiten hinein (sie werden auf den schon sichtbaren Teil
beschnitten). **Anklickbar ist ein Kind erst, wenn es ganz zu sehen ist.**
Ein Abschnitt, der beim Aufbau geöffnet wird (vor dem ersten `GUI_UPDATE`),
steht sofort offen da. Wer direkt nach `GUI_ACCORDION_OPEN` mit
`GUI_GET_Y` die Endlage eines Kindes braucht, setzt `uebergang` auf 0 oder
wartet die Dauer ab.

Ein **Baum** klappt genauso: die Kindzeilen wachsen aus ihrer Elternzeile
heraus und schrumpfen beim Zuklappen hinein, der Winkel dreht sich von `>`
nach `v`. Treffertest, Pfeiltasten und Rollen rechnen dabei schon mit dem
neuen Zustand, nur das Bild läuft nach. Der **Dateibaum** klappt weich
auf; zu geht er sofort, weil er die Kinder eines zugeklappten Ordners gar
nicht mehr liest.

Eine **Klappliste** rollt beim Öffnen von oben herab und blendet dabei ein.
Zu geht sie sofort — wer gewählt hat, will die Liste nicht mehr sehen. Ein
Klick in der Zeit des Aufrollens trifft trotzdem den Eintrag, auf den er
zeigt.

**Menüs** rollen genauso auf, auch Untermenüs. Die **Zeile unter der
Maus** blendet in Listen, Tabellen, Bäumen, der offenen Klappliste und in
Menüs weich ein, die verlassene gleichzeitig aus. Tastatur-Cursor und
offene Untermenüs stehen sofort ganz da. Das **Mausrad** rollt eine Liste
weich (siehe *Listen komfortabel*).

| Metrik | Bedeutung |
|---|---|
| `uebergang` | Dauer in Millisekunden, Vorgabe 120; 0 = springen wie früher |

```basic
GUI_METRIC_SET("uebergang", 200)   ' gemächlicher
GUI_METRIC_SET("uebergang", 0)     ' aus
```

**Nur das Überfahren blendet hinein.** Drücken und Fokus erscheinen im
selben Bild und blenden nur *aus*: wer klickt oder mit Tab weitergeht, will
die Antwort sofort sehen, nicht drei Bilder später. Das Endbild ist in jedem
Fall dasselbe wie ohne Übergang, nur der Weg dorthin ändert sich. Was ein
Programm abfragt (`GUI_HOVERED`, `GUI_CLICKED`, `GUI_FOCUSED`), gilt
weiterhin ab dem ersten Bild. Die Übergänge betreffen nur das, was man sieht.

Gerechnet wird mit der echten Bildzeit (`DELTA()`), nicht mit Bildern: bei
144 Hz ist ein Übergang genauso lang wie bei 60. Ohne Fenster (`DHRT_FRAMES`)
ist `DELTA()` fest 1/60 s, jede Aufnahme zeigt also dieselbe Stufe.

## Kacheln

Eine Kachel (`GUI_CARD`) zeigt ein Bild, darunter einen Titel und eine
Beschreibung -- und nimmt **überall** den Klick an, nicht nur auf einem
Knopf darunter. Unter der Maus hebt sie sich und bekommt einen Akzentrahmen,
gedrückt sinkt sie; mit Fokus lösen Enter und Leertaste sie aus. Ein
Doppelklick meldet sich ein Bild lang über `GUI_DOUBLE_CLICKED(k)` (der
erste Klick ist dabei schon ein `GUI_CLICKED`) -- in einer Bildergalerie
etwa „groß ansehen“.

```basic
DIM k AS GUI_WIDGET
k = GUI_CARD(win, 20, 60, 200, 190, LOADIMAGE("vorschau.png"), _
             "Schatten", "Tiefenpuffer mit weichen Kanten")
GUI_TOOLTIP(k, "examples/93_shadows.dh")
' ...
IF GUI_CLICKED(k) THEN starteBeispiel()
```

Das Bild nimmt die Innenbreite im Verhältnis 16:10 ein und füllt sie
(`GUI_IMAGE_MODE` stellt es um); ohne Bild (-1) steht nur der Text da. Die
Beschreibung wird in der Schrift des Widgets umgebrochen -- nicht kleiner;
passt sie nicht, endet die letzte Zeile mit „...“, und ein Tooltip kann den
Rest sagen. Den Titel setzt und liest man wie bei jedem Widget (`GUI_SET_TEXT`,
`GUI_TEXT`), die Beschreibung mit `GUI_CARD_SET_TEXT`/`GUI_CARD_TEXT$`. In
der `.dhform` steht die Art `card`, der Titel unter `text` und die
Beschreibung unter `placeholder`; das Bild ist ein Handle und wird wie beim
Bild-Widget nicht gespeichert.

## Kippschalter, Drehregler, runde Knöpfe

Drei Bedienelemente, die den Glas-Themen ihre Wirkung geben:

```basic
DIM t AS GUI_WIDGET
DIM k AS GUI_WIDGET
DIM b AS GUI_WIDGET

t = GUI_TOGGLE(w, "Musik", 24, 20, TRUE)          ' An/Aus-Pille
k = GUI_KNOB(w, 220, 20, 90, 0.0, 100.0, 72.0)    ' Drehregler
b = GUI_BUTTON(w, ">", 24, 285, 42, 42)
GUI_SET_ROUND(b, TRUE)                            ' runder Transport-Knopf
```

**`GUI_TOGGLE(win, text$, x, y [, an])`** — der Zustand liegt wie beim
Kästchen in `checked`, also lesbar mit `GUI_CHECKED` und setzbar mit
`GUI_SET_CHECKED`. Der Knopf gleitet beim Umlegen hinüber und die Rinne färbt
sich mit; beides läuft über einen inneren Wert, nicht sprunghaft.

**`GUI_KNOB(win, x, y, groesse, min, max [, wert])`** — verstellt durch
**senkrechtes Ziehen** (nach oben = mehr). Das ist die Bedienung von
Mischpult-Oberflächen und kommt ohne Kreisbewegung der Maus aus; 140 Pixel
entsprechen dem ganzen Bereich. Wert über `GUI_VALUE` / `GUI_SET_VALUE`.
Der Wertbogen umläuft die Metallkappe über 270°, die Kerbe zeigt die Stellung.

**`GUI_SET_ROUND(widget, an)`** — zeichnet einen Knopf rund statt eckig. Für
Knöpfe, die nur ein Sinnbild tragen: ein runder Knopf mit Dreieck darin liest
sich sofort als Abspieltaste.

Kästchen, Auswahlknöpfe und Schieber sind ebenfalls plastisch: das leere
Kästchen ist eine versenkte Mulde, das gesetzte eine gewölbte Fläche in der
Akzentfarbe; der Schieber hat eine versenkte Rinne, deren zurückgelegter Teil
eingefärbt wird, und einen metallischen Griff.


## Eigene Grafiken: 9-Slice-Skins

Wo der gezeichnete Look nicht reicht, ersetzt eine Grafik die Fläche eines
Widget-Typs:

```basic
DIM haut AS IMAGE
haut = LOADIMAGE("assets/knopf.png")
GUI_SKIN("button", haut, 12)      ' 12 px Rand
GUI_SKIN("button", -1)            ' wieder wegnehmen
```

`GUI_SKIN(art$, bild, rand)` gilt für **alle** Widgets dieser Art. Der Rest —
Beschriftung, Häkchen, Schieberegler-Griff — wird weiterhin gezeichnet; nur
der Untergrund kommt aus dem Bild.

**Warum 9-Slice und nicht einfach skalieren?** Das Bild wird in neun Stücke
geteilt: die vier Ecken bleiben unverändert, die Kanten dehnen sich nur
entlang ihrer Achse, die Mitte in beide Richtungen. Ein schlicht skaliertes
Bild würde seine runden Ecken zu Ellipsen ziehen, sobald der Knopf breiter
wird als die Vorlage.

Der Rand wird auf die halbe Bild- **und** Zielseite gedeckelt. Ein Widget, das
kleiner ist als seine Skin-Ränder, schrumpft dadurch sauber zusammen, statt
sich zu überlappen.

Zulässige Arten sind alle Widget-Namen, die `GUI_KIND` liefert (`button`,
`panel`, `textinput`, `listbox`, `progress`, …).


## Schrift je Widget

Global gilt die per `SETFONT` gesetzte Schrift. Einzelne Widgets können davon
abweichen:

```basic
DIM k AS GUI_WIDGET
k = GUI_BUTTON(w, "Gross", 20, 20, 180, 40)
GUI_SET_FONT_SIZE(k, 24)          ' nur die Groesse
GUI_SET_FONT(k, andere_schrift)   ' andere Schriftart (Handle aus LOADFONT)
```

`GUI_SET_FONT_SIZE` ändert **nur** die Größe — die Schriftart bleibt die
global gesetzte. `GUI_SET_FONT(wdg, -1)` nimmt eine eigene Schrift wieder
zurück.

**Eine Schrift für die ganze gui:** `GUI_FONT(font, groesse)`. Ohne sie
zeichnet die gui mit der Schrift, die das Programm gerade aktiv hat (solange
das die Pixelschrift ist, mit der eingebauten Sans) — wer
zwischendurch mit einer anderen zeichnet (Notensatz, Symbole, eine große
Überschrift) und `SETFONT` nicht zurückstellt, verdirbt sonst die
Oberfläche. Mit `GUI_FONT` tauscht die Laufzeit die Schrift für jeden
gui-Befehl ein und danach wieder zurück; Rückrufe aus `GUI_UPDATE` sehen
schon wieder die Schrift des Programms.

Über `GUI_STYLE_SET` / `GUI_APPLY_STYLE` lassen sich Schrift und Größe auch
als benannter Stil auf mehrere Widgets übertragen.

**Was daran wichtig ist:** Die Beschriftung wird in der Schrift *gemessen*, in
der sie auch gezeichnet wird. Andernfalls säße zentrierter Text schief und der
Beschnitt griffe an der falschen Stelle, sobald ein Widget eine eigene Schrift
oder Größe hat.


## Der Glas-Look im `ui`-Modul

Das Immediate-Mode-Modul `ui` kennt dieselben zwei Themen:

```basic
IMPORT "ui"
UI_THEME_PRESET("glas_dunkel")     ' oder "glas_hell"
```

Es bringt dieselben Metriken mit (`gradient`, `gloss`, `bevel`,
`corner_radius`, einzeln über `UI_METRIC_SET`), und ein Preset setzt Farben
**und** Plastik — wer von einem Glas-Thema auf ein flaches wechselt, behält
also keine Wölbung zurück.

Umgestellt sind Knopf, Kästchen, Schieber, Fortschritt, Eingabefeld, Panel
und Fenster. Die Knopf-Beschriftung sitzt hier ebenfalls mittig und wird im
Knopf abgeschnitten statt überzulaufen.

Alle bisherigen `ui`-Themen (`dark`, `light`, `retro`, `contrast`) stehen
weiterhin auf 0 und sehen unverändert flach aus.


## Layout: Größe nach Inhalt und Behälter

Bis hierher liegt jedes Widget dort, wo man es hinschreibt, und Anker
lassen es beim Vergrößern des Fensters mitfließen. Für ein Formular, das man
nicht Pixel für Pixel ausrechnen will, gibt es seit 2026-09-04 zwei Dinge dazu.

**Größe nach Inhalt.** `GUI_AUTOSIZE(wdg)` misst Knopf, Beschriftung,
Kästchen, Radio und Kippschalter an ihrem Text (bei Textfeldern nur die Höhe).
Dasselbe erreicht eine `0` als Breite oder Höhe beim Anlegen — gemessen wird
im nächsten `GUI_UPDATE`, denn nur dort gibt es die Schrift. `GUI_SET_BOUNDS`
hebt das Automaß wieder auf.

**Layout-Behälter.** `GUI_LAYOUT(win, art$, x, y, w, h)` legt einen
unsichtbaren Behälter an, `art$` ist `"zeile"`, `"spalte"` oder
`"raster:3"`. Was man mit `GUI_LAYOUT_ADD` hineinlegt, verteilt er in jedem
`GUI_UPDATE` neu:

```basic
DIM form AS GUI_WIDGET : form = GUI_LAYOUT(win, "spalte", 12, 12, 376, 236)
GUI_SET_ANCHOR(form, "lrtb")                  ' der Behälter fließt mit dem Fenster
GUI_LAYOUT_SET(form, "abstand", 8)

DIM lbl AS GUI_WIDGET : lbl = GUI_LABEL(win, "Nachricht", 0, 0)
DIM txt AS GUI_WIDGET : txt = GUI_TEXTAREA(win, 0, 0, 10, 10)
GUI_LAYOUT_ADD(form, lbl)                     ' Gewicht 0: eigene Höhe
GUI_LAYOUT_ADD(form, txt, 1)                  ' Gewicht 1: bekommt den Rest

DIM knoepfe AS GUI_WIDGET : knoepfe = GUI_LAYOUT(win, "zeile", 0, 0, 10, 30)
GUI_LAYOUT_SPACER(knoepfe)                    ' schiebt die Knöpfe nach rechts
GUI_LAYOUT_ADD(knoepfe, GUI_BUTTON(win, "Senden", 0, 0, 0, 0))
GUI_LAYOUT_ADD(knoepfe, GUI_BUTTON(win, "Abbrechen", 0, 0, 0, 0))
GUI_LAYOUT_ADD(form, knoepfe)                 ' Behälter im Behälter
```

Die Regeln, kurz:

- **Gewichte** teilen den Platz, der nach den festen Kindern übrig bleibt, im
  Verhältnis; Gewicht 0 behält die eigene Größe. `GUI_LAYOUT_SPACER` ist ein
  Leerraum mit Gewicht — ein Leerraum am Anfang einer Zeile drückt alles nach
  rechts.
- **Quer zur Richtung** (in einer Zeile: die Höhe) werden Kinder gedehnt
  (`dehnen`, Vorgabe an) oder nach `ausrichtung` gesetzt: 0 Anfang, 1 Mitte,
  2 Ende. `abstand` liegt zwischen den Kindern, `rand` innen am Behälter.
- Ein **Raster** hat gleich breite Spalten; die Zeilenhöhe ist die des
  höchsten Kindes darin.
- Beschriftungen in einem Behälter werden immer genau gemessen (nicht mit der
  Schätzung aus `GUI_LABEL`), sonst stimmten die Zeilen nicht.
- Ein Widget steckt in höchstens **einem** Behälter; ein Behälter darf weder
  sich selbst noch einen Vorfahren aufnehmen. Der Behälter ist **Luft für
  Klicks** — er schluckt nichts, was seinen Kindern gilt. `rahmen` zeichnet
  ihn gestrichelt, zum Entwickeln.
- Anker gelten für den **Behälter**; seine Kinder bekommen ihre Lage von ihm.

**Mindestmaße:** `GUI_SET_MIN_SIZE(wdg, min_w, min_h)` — ein gewichtetes Kind
fällt nie darunter (dann läuft die Zeile lieber über, als dass ein Knopf zu
einem Strich wird), ein verankertes Widget beim Schrumpfen des Fensters auch
nicht. Ein Behälter bringt das Maß seines Inhalts mit (feste Kinder in ihrer
natürlichen Größe, gewichtete mit ihrem Mindestmaß, Abstände und Rand dazu),
auch durch mehrere Ebenen. `GUI_LAYOUT_MIN_W/H(layout)` liefern es — der
richtige Wert für `WINDOW_MIN_SIZE`.

Kein Constraint-System — für ein Formular reicht das, und man versteht es noch. In der `.dhform` steht der Behälter mit `layout`
(Art, Maße, `kinder` als `[Index, Gewicht]`). Beispiel:
[`examples/194_gui_layout.dh`](../examples/194_gui_layout.dh).

## Einrückung beim Zeilenumbruch

`GUI_TEXTAREA_SET(ta, "auto_einzug", 1)` lässt eine neue Zeile mit der
Einrückung der alten anfangen. Das allein ist sprachfrei und schon der halbe
Nutzen; die Wörter, die eine Stufe mehr oder weniger bedeuten, kommen von
außen:

```basic
GUI_TEXTAREA_SET(ta, "auto_einzug", 1)
GUI_TEXTAREA_INDENT_WORDS(ta, ["SUB", "FUNCTION", "FOR", "WHILE", "IF"], _
                              ["THEN"], _
                              ["END", "NEXT", "WEND", "ELSE"])
```

- **`anfang`** — die Zeile fängt mit dem Wort an, die nächste rückt ein.
- **`ende`** — die Zeile endet damit. Dafür gibt es eine eigene Liste:
  `SUB` öffnet am **Anfang**, `THEN` am **Ende** — mit einer Liste rückte
  auch ein `END SUB` die nächste Zeile ein. Und `IF x THEN y = 1` endet nicht
  auf `THEN`, rückt also richtigerweise nicht ein.
- **`aus`** — steht dieses Wort **allein** in einer Zeile, rückt sie selbst
  eine Stufe zurück. Die Bedingung ist „die Zeile **ist** das Wort", nicht
  „fängt damit an": so rückt sie genau einmal aus, und was danach noch
  dazukommt (`END IF`) ändert nichts mehr. Ein eingefügter Block trifft sie
  aus demselben Grund nicht.

Die Laufzeit kennt hier keine Sprache — dasselbe Prinzip wie bei der
Faltung. Ein Textbereich ohne `auto_einzug` verhält sich unverändert.

## Das Gerüst, das mitwächst

`GUI_TEXTAREA_CLOSE_WORDS(ta, oeffner, schluesse)` setzt beim Zeilenumbruch
auch gleich die Zeile, die den Block schließt:

```basic
GUI_TEXTAREA_CLOSE_WORDS(ta, ["IF", "SUB", "FOR", "WHILE"], _
                             ["END IF", "END SUB", "NEXT", "WEND"])
```

Aus `IF x > 0 THEN` plus Enter wird damit

```
IF x > 0 THEN
    |
END IF
```

mit der Marke in der leeren Zeile. Zwei gleich lange Listen — Wort und
Abschluss gehören paarweise zusammen; das **längste** passende Wort gewinnt,
damit `DO WHILE` vor `DO` kommt. Die Schreibweise des Abschlusses bleibt, wie
sie hereinkommt: er wird geschrieben, nicht verglichen.

Drei Bedingungen, jede mit ihrem Grund:

- Die Zeile muss **einen Block öffnen** — dieselbe Frage, die schon über die
  Einrückung entscheidet. Ohne sie bekäme `IF x THEN y = 1` ein `END IF`,
  obwohl es nicht einmal einrückt.
- Hinter der Marke darf **nichts mehr stehen**, und es darf nichts markiert
  sein: sonst landete der Rest der Zeile hinter dem Abschluss.
- Der Block darf **nicht schon geschlossen** sein. Dafür geht die Laufzeit
  nach unten: tiefer eingerückte Zeilen sind der Rumpf, eine Zeile aus der
  `aus`-Liste auf gleicher Höhe gehört noch dazu (`ELSE`, `CASE`), alles
  andere beendet die Suche. Ohne das säte jedes Enter am Ende einer
  bestehenden `SUB`-Zeile ein zweites `END SUB`. Bei krumm eingerückten
  Dateien fällt die Antwort auf „nicht geschlossen" — ein Abschluss zu viel
  ist leichter zu sehen als einer zu wenig.

Bei **mehreren Schreibmarken** bleibt es beim bloßen Umbruch: fünf Abschlüsse
auf einmal will niemand. Zwei leere Listen schalten es ab.

## Reiter schließen

`GUI_TABS_CLOSABLE(win, TRUE)` gibt jedem Reiter ein Kreuz; `GUI_TAB_CLOSED(win)`
sagt, welcher weg soll (-1 = keiner), transient wie `GUI_CLICKED`. Getroffen
wird über das Kreuz oder — wie im Browser — über die **mittlere** Maustaste
irgendwo auf dem Reiter.

**Geschlossen wird nichts.** Was ein geschlossener Reiter bedeutet, weiß nur
das Programm: an ihm hängen seine Widgets, und vielleicht will es erst
fragen, ob Ungesichertes verloren gehen darf. Ein Klick neben das Kreuz
schaltet um wie zuvor; ohne den Schalter ändert sich gar nichts, die Reiter
sind dann nur schmaler.

## Der Tabulator, wenn er mehr als eines bedeutet

`GUI_TEXTAREA_SET(ta, "tab_meldet", 1)` gibt den Tabulator ganz dem
Aufrufer: das Feld rückt nicht ein, sieht nicht nach Abkürzungen, sondern
**meldet** ihn über `GUI_TEXTAREA_TAB_HIT(ta)` — transient wie
`GUI_CLICKED`, ein Tastendruck ist ein Ereignis.

Der Grund ist die Reihenfolge. Wer im selben Feld drei Bedeutungen für den
Tabulator hat — zum nächsten Platzhalter springen, ein Schnipsel aufklappen,
sonst einrücken — kann sie nur selbst der Reihe nach abfragen; die Laufzeit
entschiede die ersten beiden vorher. Dann gehört ihm aber auch das
Einrücken: `GUI_TEXTAREA_CURSOR` sagt die Spalte, `GUI_TEXTAREA_INSERT`
setzt die Leerzeichen bis zur nächsten. Ohne den Schalter bleibt alles, wie
es war.

Das Feld **behält** die Taste damit: der Tabulator schaltet dann nicht
zusätzlich den Fokus weiter, sonst täte eine Taste zwei Dinge. Ein Feld,
aus dem man per Tabulator herauskommen soll, setzt den Schalter also
nicht.

## Mehrere Schreibmarken im Textbereich

**Alt+Klick** legt eine weitere Schreibmarke, **ESC** räumt sie weg, ebenso
ein gewöhnlicher Klick, ein Rechtsklick, Strg+A und `GUI_TEXTAREA_GOTO`/
`GUI_TEXTAREA_SELECT` -- die meinen alle **eine** Stelle; ein
Programm setzt sie mit `GUI_TEXTAREA_ADD_CARET`. Tippen, Enter, Rücktaste,
Entf, Tabulator und Einfügen wirken dann an **jeder** Marke, und die Pfeile
bewegen alle — blieben die weiteren stehen, liefen sie beim ersten
Tastendruck auseinander.

Alles läuft durch **eine** Stelle (`an_marken`): sie sagt für jede Marke,
welcher Bereich weicht und was hineinkommt, und arbeitet von **hinten nach
vorn**. Dann bleiben die Stellen der noch offenen Marken gültig, und es
braucht keine Buchführung über Verschiebungen. Mit einer einzigen Marke ist
das genau der Weg von vorher — ein Textbereich ohne Alt+Klick verhält sich
also unverändert.

Zwei Dinge bleiben bei der **führenden** Marke: Kopieren und Ausschneiden
(was mehrere Stücke in der Zwischenablage bedeuten sollen, ist außerhalb des
Programms nicht ausgemacht), und Strg+A räumt die weiteren weg — eine
Auswahl über alles und daneben noch drei Marken ergäbe kein Bild, das
jemand im Kopf hätte.

## Faltung im Textbereich

Ein zugeklappter Block verbirgt seine inneren Zeilen; die Kopfzeile bleibt
stehen und trägt dahinter eine Sprechblase („… 12 Zeilen"). In der
Nummernspalte steht an jeder Kopfzeile ein Dreieck — nach unten offen, nach
rechts zugeklappt —, und ein Klick darauf schaltet um, ohne die Schreibmarke
mitzunehmen.

**Welche Zeilen einen Block bilden, sagt das Programm**, nicht die Laufzeit:

```basic
' Die Blöcke aus CODE_SYMBOLS$ -- von/bis sind schon Zeilennummern
GUI_TEXTAREA_FOLDABLE(ta, [1, 14, 30], [12, 22, 44])
GUI_TEXTAREA_FOLD(ta, 14)          ' umschalten
GUI_TEXTAREA_FOLD_ALL(ta, TRUE)    ' alles zu (nur die äußeren)
```

Die Laufzeit zählt keine Einrückung und kennt hier keine Sprache — ein
Textbereich mit YAML, Markdown oder eigenen Abschnitten faltet mit denselben
zwei Feldern. Ohne faltbare Blöcke kostet die Faltung keinen Platz: die
Nummernspalte wird nur breiter, wenn es Dreiecke zu zeigen gibt.

Drei Dinge sind nicht offensichtlich:

- **Der engste Block gewinnt.** `GUI_TEXTAREA_FOLD(ta, zeile)` faltet den
  kleinsten faltbaren Block um die Zeile — sonst nähme eine Methode beim
  Zuklappen ihre ganze Klasse mit.
- **Eine Marke im Verborgenen klappt auf.** Klicks und Pfeile laufen über die
  sichtbaren Zeilen und kommen gar nicht hinein; `GUI_TEXTAREA_GOTO`,
  Links/Rechts und die Rücktaste können es. Der Block geht dann auf, statt
  die Marke auszuweichen: bei einem Suchtreffer will man die Fundstelle
  sehen. Umgekehrt wandert die Marke beim Zuklappen auf die Kopfzeile.
- **Die Faltung hängt an Zeilennummern.** Eine Änderung darüber schiebt sie
  mit; wer im Block selbst tippt, klappt ihn auf; `GUI_SET_TEXT` räumt sie
  weg (der neue Text hat andere Zeilen). Was gerade zugeklappt ist, liest
  `GUI_TEXTAREA_FOLDS` — genug, um es beim nächsten Öffnen der Datei wieder
  herzustellen.

## Zeilenumbruch im Textbereich

Der Textbereich war ein Code-Feld: lange Zeilen rollen waagerecht. Für
Notizen und Briefe schaltet `GUI_TEXTAREA_SET(ta, "umbruch", 1)` den Umbruch
an Wortgrenzen ein (ein Wort, das allein nicht passt, bricht im Zeichen).
Pos1, Ende und die Pfeile bewegen sich dann in **sichtbaren** Zeilen, wie in
jedem Editor (`Strg+Pos1`/`Strg+Ende` gehen immer an den Anfang bzw. das
Ende des ganzen Textes); Zeilennummern stehen nur an der ersten Zeile eines Absatzes;
`GUI_TEXTAREA_VIEW` zählt weiter logische Zeilen. Mit Umbruch gibt es keinen
waagerechten Versatz. In der `.dhform`: `wrap_text`.

## Datenbindung

Der sechste Pilot füllte drei Formulare von Hand aus der Datenbank und schrieb
sie von Hand zurück: je Feld ein `GUI_SET_TEXT`, ein Parameter im `UPDATE`,
und ein zusammengeklebter Text für die Frage „geändert?". Seit 2026-09-05
trägt ein Widget einen **Schlüssel**, und ein Aufruf erledigt das Formular:

```basic
GUI_BIND(tfName, "name", "kunde")
GUI_BIND(tfPlz, "plz", "kunde")
GUI_BIND(cbAktiv, "aktiv", "kunde")
GUI_BIND(ddArt, "art", "kunde")

' laden, speichern, fragen -- ohne eine einzige Spaltenliste im Programm
IF NOT GUI_FORM_LOAD(win, db, "kunden", id, "kunde") THEN status("weg")
IF GUI_VALIDATE(win) = 0 THEN id = GUI_FORM_SAVE(win, db, "kunden", id, "kunde")
IF GUI_FORM_CHANGED(win, "kunde") THEN nachfragen()
```

- **Formularname** (dritter Parameter, Vorgabe leer): mehrere Formulare in
  einem Fenster — etwa auf Reitern — halten sich damit auseinander, und
  derselbe Schlüssel `name` darf in zweien vorkommen.
- **Was gebunden werden kann:** Textfeld, Textbereich, Beschriftung,
  Kästchen, Kippschalter, Klappliste, Schieber, Drehfeld, Drehregler, Datums-
  und Farbwähler. Der Schlüssel darf nur Buchstaben, Ziffern und `_`
  enthalten — er wird ein Spaltenname.
- **Werte:** `GUI_FORM_GET` liefert alles als Text (Kästchen `1`/`0`,
  Klappliste ihren Index, Zahlen mit Punkt). `GUI_FORM_SET` nimmt jede MAP und
  ist tolerant: `"ja"`, `1` oder `TRUE` setzen einen Haken, ein
  Eintragstext oder ein Index wählt in der Klappliste, eine Zahl als Text
  landet im Regler. Nicht genannte Schlüssel lassen ihr Widget stehen.
- **Datenbank:** `GUI_FORM_LOAD` liest `SELECT schlüssel… FROM tabelle WHERE
  id = ?` und liefert FALSE, wenn es die Zeile nicht gibt; `GUI_FORM_SAVE`
  schreibt `INSERT` (bei `id < 0`, liefert die neue id) oder `UPDATE`. Die
  Spalte heißt `id` — die Konvention von SQLite. Gespeichert wird
  **typisiert**: ein Zahlenfeld als Zahl (außer es beginnt mit einer Null vor
  einer Ziffer wie die Postleitzahl `01234` — das bleibt Text; `0,99` ist
  eine Zahl; leer ist es NULL), ein Kästchen als 0/1, eine Klappliste als Index, ein Regler als
  Kommazahl, alles andere als Text. Ein **Geldfeld** (`zahlen` 3) wird
  getippt und gezeigt wie eine Kommazahl mit zwei Stellen und gebunden als
  INTEGER in Cent — `48,50` im Feld ist `4850` in der Spalte, und beim Laden
  wird aus `4850` wieder `48,50`. Eine Zahl, die `GUI_FORM_SET` bekommt, sind
  dort ebenfalls Cent; ein Text steht da, wie er kommt. Eine **Klappliste mit
  Werten** (`GUI_LISTBOX_SET_DATA` je Eintrag) bindet den Wert des gewählten
  Eintrags statt seiner Nummer — gezeigt `19 %`, gespeichert `19` (als Zahl,
  wenn er eine ist; ohne Auswahl NULL), beim Laden wird der Eintrag mit
  diesem Wert gewählt. Was das Programm sonst umrechnet, bindet es nicht und
  schreibt es selbst.
- **Nichts gespeichert:** `GUI_FORM_SAVE` liefert **0**, wenn das `UPDATE`
  keine Zeile getroffen hat, und `GUI_FORM_CONFLICT$` sagt `geloescht` (die
  Zeile gibt es nicht mehr) — bis 2026.30 lieferte es die id, als wäre
  gespeichert worden, und die Eingabe war still weg.
- **Gleichzeitig bearbeiten:** `GUI_FORM_VERSION(win, "stand", formular$)`
  nennt eine ganzzahlige Spalte, die jedes Speichern hochzählt. `GUI_FORM_LOAD`
  merkt sich ihren Stand, `GUI_FORM_SAVE` schreibt nur
  `… WHERE id = ? AND stand = <beim Laden>` — hat ein anderer inzwischen
  gespeichert, trifft es nichts, liefert 0 und `GUI_FORM_CONFLICT$` sagt
  `geaendert`. Die Eingaben stehen dann noch im Formular; das Programm fragt
  „neu laden oder überschreiben?“ und überschreibt bewusst mit dem sechsten
  Argument `TRUE`. Ein neuer Datensatz bekommt `stand = 1`. Ohne vorheriges
  `GUI_FORM_LOAD` weiß das Formular nicht, welchen Stand es bearbeitet — das
  ist ein Fehler.

```basic
GUI_FORM_VERSION(win, "stand", "m")
DIM id AS INTEGER : id = GUI_FORM_SAVE(win, db, "mitglied", aktId, "m")
IF id = 0 THEN
    IF GUI_FORM_CONFLICT$(win, "m") = "geaendert" THEN nachfragen() ELSE status("gelöscht")
END IF
```
- **Geändert?** Beim Binden, nach `GUI_FORM_SET/LOAD/SAVE/CLEAR` und nach
  `GUI_FORM_CLEAN` gilt der Stand als sauber; `GUI_FORM_CHANGED` vergleicht
  dagegen. Damit ist die Rückfrage „Speichern | Verwerfen | Abbrechen" eine
  Zeile.
- In der `.dhform`: `bind` und `form`.

Die Vereinsverwaltung (`examples/verein/`) zeigt alles zusammen an einem
Server, an dem mehrere Leute gleichzeitig arbeiten.

Bewusst nicht: Tabellenzeilen an Listen binden, Fremdschlüssel auflösen,
Verbunde. Das ist die Grenze zwischen Formular und ORM, und hinter ihr ist
ein `DB_QUERY` ehrlicher.

## Formularprüfung

Der sechste Pilot (die Rechnungsverwaltung) hat dieselbe Prüfung dreimal von
Hand geschrieben: Pflichtfeld, Postleitzahl, E-Mail, Zahl, Datum, jedes Mal
mit Fehlertext, Fokus und einer roten Beschriftung. Seit 2026-09-05 hängen
**Regeln am Feld**, und ein Aufruf prüft das Fenster:

```basic
GUI_RULE(tfName, "pflicht", "Der Name fehlt.")
GUI_RULE(tfName, "laenge", 2, 60)
GUI_RULE(tfPlz, "muster", "[0-9]{5}", "Eine Postleitzahl hat fünf Ziffern.")
GUI_RULE(tfMail, "email")
GUI_RULE(tfPreis, "zahl") : GUI_RULE(tfPreis, "bereich", 0, 100000)
GUI_RULE(tfDatum, "datum")
GUI_RULE(cbAgb, "pflicht", "Bitte zustimmen.")
GUI_ERROR_LABEL(tfName, lblFehler)         ' die Meldung erscheint hier

IF GUI_CLICKED(bSpeichern) THEN
    IF GUI_VALIDATE(win) = 0 THEN speichern()
END IF
```

- **Arten:** `pflicht` (Text nicht leer; Klappliste gewählt; Kästchen an),
  `zahl` (Komma oder Punkt), `ganz`, `bereich a b`, `laenge min max` (in
  Zeichen), `email`, `datum` (`JJJJ-MM-TT`, echter Kalendertag), `muster`
  (regulärer Ausdruck, gilt für die **ganze** Eingabe). Der letzte Text ist
  die eigene Meldung; ohne sie gilt eine deutsche Vorgabe.
- **Leer lässt jede Regel außer `pflicht` durch.** Ob ein Feld leer sein darf,
  sagt allein `pflicht` — sonst hieße „Bereich 1..10" zugleich „muss
  ausgefüllt sein", und das sieht man der Regel nicht an.
- `GUI_VALIDATE(win)` prüft alle sichtbaren, bedienbaren Felder mit Regeln,
  liefert die Zahl der Fehler und setzt den Fokus auf das erste falsche Feld.
  Jedes Feld mit Fehler bekommt einen roten Rahmen; seine Meldung steht im
  Tooltip (vor einem eigenen Hilfetext) und in der Beschriftung aus
  `GUI_ERROR_LABEL`. Felder auf einem anderen Reiter oder ausgeblendete
  zählen nicht — ein Fehler dort wäre einer ohne Ausweg.
- `GUI_SET_ERROR(feld, meldung$)` setzt eine Meldung von außen, etwa
  „Nummer schon vergeben" aus der Datenbank; leer nimmt sie zurück.
  `GUI_CLEAR_ERRORS(win)` löscht alle. Neue Werte durch `GUI_FORM_SET`,
  `GUI_FORM_LOAD` oder `GUI_FORM_CLEAR` nehmen die Meldungen ihrer Felder
  mit — sie galten dem alten Inhalt.
- `GUI_VALIDATE_LIVE(win, TRUE)` prüft ein Feld, sobald der Fokus es
  verlässt — nicht bei jedem Anschlag: eine halb getippte Adresse ist keine
  falsche. Geprüft wird nur, was sich seit dem Fokus geändert hat oder
  schon eine Meldung trägt: ein Feld, das man nur durchquert, ist nicht
  falsch (ein leeres Pflichtfeld meldet `GUI_VALIDATE` beim Speichern). Ein
  Dialog, der den Fokus nur leiht, ist kein Verlassen.
- Regeln stehen in der `.dhform` (`rules`, `error_label`), etwa
  `pflicht; laenge 2 60; email`.

Bewusst nicht: eine eigene Regel als FUNCREF. Was eine Regel nicht kann,
prüft das Programm nach `GUI_VALIDATE` selbst und meldet es mit
`GUI_SET_ERROR` — dann läuft es durch dieselbe Anzeige.

## Feinschliff: Schieber, Fortschritt, Bild, Baum, Panel, Ziehen

Die kleinen Dinge, an denen man eine Anwendung von einer Demo unterscheidet
(seit 2026-09-05):

- **Senkrechter Schieber** `GUI_VSLIDER(win, x, y, h, min, max, default)`:
  wie `GUI_SLIDER`, nur steht `h` statt `w`, und der Wert wächst nach oben —
  wie an jedem Mischpult. Pfeil hoch/rechts erhöht, Pos1/Ende springen.
- **Unbestimmter Fortschritt** `GUI_PROGRESS_SET(p, "unbestimmt", 1)`: ein
  Band läuft, getrieben von der Zeit, nicht vom Wert. Für alles, dessen
  Dauer man nicht kennt (Suche, Verbindung). `0` schaltet zurück.
- **Bildmodi** `GUI_IMAGE_MODE(img, modus$)`: `strecken` (wie bisher),
  `einpassen` (ganz sichtbar, Seitenverhältnis bleibt, zentriert),
  `fuellen` (Fläche voll, Überstand abgeschnitten), `mitte` (Originalgröße),
  `kacheln`. `GUI_IMAGE_MODE_GET` liest ihn.
- **Baumsymbole** `GUI_TREE_ICON(tree, node, bild)` und
  `GUI_TREE_COLOR(tree, node, farbe)`: sobald ein Knoten ein Sinnbild hat,
  bekommt jede Zeile den Platz dafür, sonst stünden die Namen versetzt.
- **Rollendes Panel** `GUI_PANEL_ADD(panel, wdg)`: die Kinder behalten ihre
  Lage im Fenster (`GUI_GET_Y` ändert sich beim Rollen nicht), das Panel legt
  nur einen Blick-Versatz darüber. Was herausgerollt ist, ist weder zu sehen
  noch zu treffen. Mausrad über dem Panel rollt (eine Liste darin bekommt das
  Rad zuerst), ein Rollbalken erscheint, sobald der Inhalt höher ist;
  `GUI_PANEL_SCROLL`/`_GET` setzen und lesen ihn. Ein Layout-Behälter im Panel
  nimmt seine Kinder mit. Kinder nach dem Panel anlegen, sonst liegen sie
  unter seiner Fläche. Ein rollendes Panel in einem rollenden Panel gibt es
  nicht.
- **Ziehen zwischen Widgets**: `GUI_DRAGGABLE(wdg, TRUE)` macht ein Widget
  zur Quelle (bei Liste, Baum und Tabelle die getroffene Zeile -- bei der
  Tabelle die Datenzeile mit dem Text ihrer ersten Zelle --, sonst das Widget
  selbst mit seinem Text), `GUI_DROP_TARGET(wdg, TRUE)` zur Ablage. Ein
  Druck wird ab 5 px Bewegung zum Zug — ein Klick bleibt ein Klick. Während
  des Zugs hängt der Text an der Maus und die Ablage darunter bekommt einen
  Rahmen; `GUI_DRAGGING()` liefert die Quelle. Beim Loslassen über einer
  Ablage meldet `GUI_DROPPED(ziel)` **ein Bild lang** (wie `GUI_CLICKED`),
  dazu `GUI_DROP_TEXT()`, `GUI_DROP_SOURCE()`, `GUI_DRAG_INDEX()` (Zeile in
  der Quelle) und `GUI_DROP_INDEX()` (Zeile in der Ablage, -1 = keine).
  Losgelassen neben einer Ablage verpufft der Zug still. **Innerhalb
  derselben Liste sortiert die Liste selbst um** — das ist die eine
  Bedeutung, die ein Zug dort haben kann; was sonst mit dem Eintrag
  geschieht, entscheidet das Programm:

  ```basic
  GUI_DRAGGABLE(vorrat, TRUE) : GUI_DROP_TARGET(einkauf, TRUE)
  ...
  IF GUI_DROPPED(einkauf) THEN
      GUI_LISTBOX_ADD(einkauf, GUI_DROP_TEXT())
      GUI_LISTBOX_REMOVE(vorrat, GUI_DRAG_INDEX())
  END IF
  ```

- **Kästchen, Radio und Kippschalter** reichen seit 2026-09-05 über ihre
  Beschriftung: ein Klick auf den Text trifft, und ein Layout-Behälter
  reserviert den ganzen Platz. Das Kästchen selbst behält die Größe der
  Metrik `check_size`, wie breit das Rechteck auch ist.
- **Zeigerformen** kommen von selbst, und zwar nach der STELLE im Widget,
  nicht nur nach seiner Art:

  | Wo | Zeiger |
  |---|---|
  | Textfeld, Text im Textbereich, bearbeitbare Klappliste (links vom Pfeil), Filterzeile und Zelle in Bearbeitung einer Tabelle, Umbenennen in Liste und Baum, gesetzter Text | Textstrich |
  | Nummernspalte und Rollbalken des Textbereichs | Pfeil |
  | Knopf, Kachel, Kästchen, Radio, Kippschalter, Farbfeld im Textbereich, Verweis im gesetzten Text, Kopf einer sortierbaren Tabelle, bedienbarer Knopf der Werkzeugleiste (und ihr »), klickbares Feld der Statusleiste, Teil der Pfadleiste (nicht der letzte) | Hand |
  | Spaltenkante im Tabellenkopf (auch während des Ziehens), Trenner, Fenstergriff | Doppelpfeil |
  | Farbfeld und Streifen des Farbwählers | Kreuz |
  | Ziehen: über einem Ablageziel oder der eigenen Quelle Hand, sonst »verboten« | |
  | gesperrtes Widget, alles andere | Pfeil |

  Die gui meldet je Bild einen Wunsch, gesetzt wird er beim `FLIP` — nur bei
  Wechsel. **Die Form des Programms hat Vorrang:** `MOUSE_CURSOR(form$)`
  bleibt stehen, bis das Programm eine andere nennt, und
  `MOUSE_CURSOR("auto")` gibt den Zeiger an die gui zurück (bis 2026-09-27
  setzten beide raylib direkt, und wer seine Form wieder loswerden wollte,
  musste raten, was die gui dort gezeigt hätte). `GUI_SET_CURSOR(wdg,
  form$)` gibt einem Widget eine eigene Form — für Zeichenflächen, auf denen
  das Programm selbst etwas anbietet; neben den Standardformen gehen auch
  `warten`, `arbeitet`, `hilfe`, `kopieren`, `stift`, `pipette` und Zeiger
  aus `MOUSE_CURSOR_NEW(bild, bx, by)`. `MOUSE_CURSOR_GET$()` sagt, welche
  Form gilt. `GUI_CURSORS(FALSE)` schaltet die Formen der gui ab.

In der `.dhform`: `vertical`, `indeterminate`, `mode`, `draggable`,
`drop_target`, `panel` (mit `kinder` als Indizes und `scroll`). Baumsymbole
und -farben stehen nicht in der Datei (Symbole sind Textur-Handles).
Beispiel: [`examples/195_gui_feinschliff.dh`](../examples/195_gui_feinschliff.dh).

## Ereignisse

Sieben Rückrufe je Widget, alle über FUNCREF (parameterlos):

| Befehl | Wann |
|---|---|
| `GUI_ON_CLICK(widget, handler)` | angeklickt |
| `GUI_ON_CHANGE(widget, handler)` | Wert/Text geändert |
| `GUI_ON_HOVER(widget, fn)` | Maus **betritt** das Widget |
| `GUI_ON_LEAVE(widget, fn)` | Maus verlässt es |
| `GUI_ON_FOCUS(widget, fn)` | bekommt die Eingabe |
| `GUI_ON_BLUR(widget, fn)` | verliert sie — der Punkt, an dem man eine Eingabe prüft |
| `GUI_ON_ENTER(tf, handler)` | Enter im Textfeld (nur `GUI_TEXTINPUT`) |

Die letzten vier sind **Flanken**: sie feuern beim Übergang, nicht in jedem
Bild, solange der Zustand anhält. Ausgelöst werden sie in `GUI_UPDATE`;
aufgerufen wird der Handler danach, damit er die Oberfläche nicht mitten im
Zustands-Update umbauen kann.

**Fokus bekommt jedes bedienbare Widget** (seit 2026-08-30 — vorher nur
Textfeld, Textbereich und Zahlenfeld). `on_focus`/`on_blur` feuern damit auch
an Knopf, Kästchen, Klappliste und Baum, sobald `TAB` oder ein Klick dort
landet. Reine Deko (Beschriftung, Panel, Trennlinie, Gruppe, Werkzeugleiste,
Fortschritt, Bild, Zeichenfläche) bekommt weiterhin keinen Fokus und feuert
die beiden Flanken nie.

Alle sieben überleben `GUI_SAVE`/`GUI_LOAD` bzw. `GUI_TO_JSON`/`GUI_FROM_JSON`
— das ist der Weg, über den ein entworfenes Formular seine Handler
bekommt.

## Bedienung ohne Maus

`TAB` / `SHIFT+TAB` wandert durch **alle bedienbaren Widgets** des aktiven
Fensters, in Anlege-Reihenfolge und nur über sichtbare, eingeschaltete. Reine
Deko wird übersprungen — sonst müsste man sich durch Beschriftungen
hindurchtabben. Das fokussierte Widget bekommt einen **Ring in der
Akzentfarbe**; ohne sichtbaren Fokus wäre die Navigation wertlos.

| Taste | Wirkung |
|---|---|
| `TAB` / `SHIFT+TAB` | nächstes / vorheriges Widget |
| `LEERTASTE`, `ENTER` | Knopf auslösen, Klappliste auf/zu, Baumknoten auf/zuklappen; Kästchen/Schalter umschalten und Radio wählen nur mit `LEERTASTE` (Enter drückt dort den Standard-Knopf) |
| `←` `→` `↑` `↓` | Regler/Drehknopf verstellen (ein Zwanzigstel des Bereichs je Druck), Trenner verschieben (8 px), Auswahl in Liste/Klappliste/Baum bewegen |
| `POS1` / `ENDE` | Regler/Drehknopf auf Minimum / Maximum |
| `→` / `←` im Baum | aufklappen bzw. ins Kind / zuklappen bzw. zum Elternknoten |
| `ESC` | offene Klappliste schließen |
| `F10` oder `ALT` allein | Menüleiste öffnen (erster Eintrag markiert); `←`/`→` wechseln das Menü oder öffnen ein Untermenü, `↑`/`↓` laufen, `POS1`/`ENDE` springen, ein Buchstabe springt zum passenden Eintrag, `ENTER` wählt, `ESC` schließt eine Ebene — dasselbe in einem offenen Kontextmenü |

Die **Tab-Reihenfolge** ist die des Anlegens. Wer sie anders will — etwa
weil ein Feld nachträglich dazukam —, setzt `GUI_SET_TAB_INDEX(wdg, n)`:
Widgets mit einem Index über 0 kommen zuerst, aufsteigend, der Rest folgt
wie gehabt. Ein Widget, das per Tastatur den Fokus bekommt, zeigt nach
kurzem Verweilen seinen **Tooltip** unter sich — der Hilfetext stand sonst
nur der Maus zur Verfügung.

Welches Widget gerade dran ist, liefert `GUI_FOCUSED()` (`-1` = keins) —
gedacht für eine Statuszeile oder einen Hilfetext zum aktiven Feld. Setzen
lässt sich der Fokus mit `GUI_FOCUS(wdg)`.

```basic
' Hilfetext zum Widget unter dem Fokus
DIM aktiv AS GUI_WIDGET
aktiv = GUI_FOCUSED()
IF aktiv = feldName THEN TEXT(10, 220, "Vor- und Nachname eingeben")
IF aktiv = knopfOk THEN TEXT(10, 220, "Uebernimmt die Aenderung")
```

> **Stolperstein:** Benutzt dein Programm `ESC` zum Beenden, prüfe vorher, ob
> gerade eine Klappliste offen ist oder eine Tabellenzelle bearbeitet wird
> (`GUI_TABLE_EDITING_ROW < 0`) — sonst beendet die Taste das Programm,
> während der Benutzer nur ein Popup schließen wollte.

## Barrierefreiheit

Ein Bildschirmleser (Windows: NVDA, JAWS, die Sprachausgabe), die Lupe und
die Sprachsteuerung fragen ein Fenster über die Schnittstelle des Systems
ab — unter Windows *UI Automation*. raylib malt Pixel und meldet dem
System keine Bedienelemente; bis September 2026 war jedes
Drachenhauch-Fenster für diese Programme ein Titel und sonst nichts
(gemessen: null Nachkommen im UIA-Baum, siehe
[entwurf-barrierefreiheit.md](intern/entwurf-barrierefreiheit.md)).

Seither **meldet das `gui`-Modul seinen Baum von selbst**, über die
Rust-Bibliothek [AccessKit](https://accesskit.dev/): jedes Fenster, jedes
Widget mit Rolle, Beschriftung, Wert, Lage und Zustand, die Menüleiste
samt Einträgen und Kürzeln, die Reiter, Listeneinträge, Tabellenzeilen und
Baumknoten. Und die Gegenrichtung geht auch: klickt ein Hilfsprogramm einen
Knopf, feuern `GUI_CLICKED` und `GUI_ON_CLICK` wie bei einem Mausklick;
setzt es den Fokus oder einen Text, sind es dieselben Wege wie bei der
Tastatur. **Ein Programm muss dafür nichts tun.** Gebaut wird der Baum nur,
wenn ein Hilfsprogramm danach fragt — ein Spiel ohne Bildschirmleser zahlt
nichts.

Was das Programm beisteuern kann:

| Befehl | Beschreibung |
|---|---|
| `GUI_ANNOUNCE(text$[, urgent])` | einen Satz an den Bildschirmleser des Nutzers geben — er spricht ihn mit seiner Stimme (höflich: nach dem laufenden Satz; urgent: sofort). Ohne Hilfsprogramm passiert nichts. Für alles, was sonst nur in einer Statuszeile steht: „Rechnung gespeichert“, „3 Zeilen gelöscht“. Die letzte steht in `GUI_STATE$` |
| `GUI_SCREENREADER()` | `TRUE`, sobald ein Hilfsprogramm den Baum angefordert hat — etwa um mehr anzusagen oder Bewegung abzuschalten |
| `GUI_SET_TAB_INDEX(widget, index)` | Tab-Reihenfolge festlegen: Widgets mit Index über 0 zuerst, aufsteigend; 0 (Vorgabe) = Reihenfolge des Anlegens |
| `GUI_GET_TAB_INDEX(widget)` | den gesetzten Index lesen (0 = Anlege-Reihenfolge) |
| `GUI_A11Y_CHECK$([win])` | die Oberfläche prüfen: eine Zeile je Befund, `""` = nichts gefunden; ohne Fenster alle sichtbaren |

**Selbst prüfen.** `GUI_A11Y_CHECK$` findet, was eine Oberfläche für
Menschen mit schwacher Sicht, mit Bildschirmleser oder unruhiger Hand
schwer macht -- mit denselben Farben und Lagen, die die gui zeichnet:

- **Kontrast** der Schrift auf ihrem Grund unter 4,5:1 (große Schrift ab
  24 Punkten: 3:1, WCAG 1.4.3); abgeschaltete Widgets zählen nicht.
- **Kein Name** für den Bildschirmleser: ein bedienbares Widget ohne Text,
  ohne Beschriftung davor und ohne `GUI_TOOLTIP`. Ein Knopf nur mit
  Sinnbild heißt für den Leser wie sein Hilfetext.
- **Zu kleine Ziele**: unter 24 × 24 Punkten nur, wenn ein Kreis von 24
  Punkten um die Mitte kein anderes Ziel berührt (WCAG 2.5.8).
- **Tab springt zurück**: nach oben, ohne eine neue Spalte rechts zu
  beginnen, oder in derselben Zeile gegen die Leserichtung (im gespiegelten
  Fenster von rechts). Den Befund bekommt das Widget, zu dem Tab springt;
  `GUI_SET_TAB_INDEX` stellt die Reihenfolge richtig (WCAG 2.4.3).

```basic
IMPORT "gui"
SCREEN(420, 200, "Pruefen", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Pruefen", 10, 10, 400, 180)
DIM weg AS GUI_WIDGET : weg = GUI_BUTTON(w, "", 20, 20, 32, 32)
DIM befund AS STRING : befund = GUI_A11Y_CHECK$()
IF befund <> "" THEN PRINT befund
' button bei 20,20 in "Pruefen": kein Name fuer den Bildschirmleser -- ...
```

Gemessen wird auf dem eigenen Grund eines Widgets, sonst auf dem des
Fensters -- ein farbiges Panel darunter kennt die Prüfung nicht. Der
Inspektor (`GUI_INSPECTOR`) nennt die Befunde zum gewählten Widget; die
eingebauten Themen bestehen die Prüfung.

**Beschriftungen.** Ein Eingabefeld hat keinen eigenen Text; der
Bildschirmleser nimmt die **Beschriftung links daneben** (gleiche Zeile)
oder **direkt darüber** (gleiche linke Kante). Gibt es keine, gilt der Tooltip als Name. Eine Fehlermeldung aus
der Formularprüfung wird als Beschreibung mitgelesen. Wer ein Feld ohne
Nachbar-Beschriftung baut, gibt ihm also wenigstens einen `GUI_TOOLTIP`.

**Was das Toolkit sonst schon mitbringt:** Bedienung ohne Maus (oben),
`GUI_SCALE` für große Schrift, das Thema `contrast` (Weiß auf Schwarz,
gelbe Rahmen, Kontrast 21:1) über `GUI_THEME_PRESET("contrast")`; alle
eingebauten Themen liegen mit allen Texten über dem WCAG-Wert von 4,5:1 --
auch die gedämpfte Schrift (`muted_fg`, Platzhalter) auf dem Fenster und im
Feld und die gewählte Zeile einer Tabelle.

**Was das Programm tun muss — und nur es kann:** nie eine Information nur
über Farbe geben (das rote Feld hat deshalb auch eine Meldung), jede
Mausgeste auch als Taste anbieten (das `gui` tut es, die Zeichenfläche
nicht), Ton nie als einzige Rückmeldung, Bewegung abschaltbar machen. Und
eine Zeichenfläche ist für den Leser ein Bild: was darauf passiert, sagt
man ihm mit `GUI_ANNOUNCE` — oder mit `SPEAK` (siehe
[module-audio.md](module-audio.md)), das ohne Leser die Systemstimme nimmt
und mit Leser dessen Stimme; das geht auch in einem Programm ohne gui.

**Eingabemethoden (IME):** wer Japanisch, Chinesisch oder Koreanisch über
eine Eingabemethode schreibt, sieht die **Umwandlung im Feld** — die noch
unfertige Vorschau steht unterstrichen an der Schreibmarke des Textfelds
oder Textbereichs mit Fokus, die Kandidatenliste des Systems daneben; mit
der Bestätigung wird das Ergebnis eingefügt, durch dieselben Grenzen wie
getippter Text (Höchstlänge, Zahlenfilter, Rückgängig, `on_change`).
Während der Umwandlung gehören Pfeile und Enter der Eingabemethode. Das
gilt nur, solange ein Textfeld den Fokus hat; ohne eines (ein Spiel mit
`INKEY$`) läuft die Eingabemethode wie bisher über ihr eigenes Fenster.
Windows; nach der Windows-Dokumentation gebaut und ohne installierte
Eingabemethode nicht nachgemessen — wer eine hat, ist die Abnahme. Was das
Feld anzeigen kann, steht in
[builtins-grafik.md](builtins-grafik.md#umlaute-euro-und-fremde-schriften)
— Kanji, Hangul und Emoji werden auf Zuruf nachgeladen.

**Grenzen (Stand 2026-09-06):** Gemessen ist das unter Windows. Die
Adapter für macOS (VoiceOver, NSAccessibility) und Linux (Orca, AT-SPI über
D-Bus) sind eingehängt und werden in der CI auf den echten Systemen
übersetzt — **gelaufen ist dort noch nichts**, weil es hier weder Mac noch
Linux gibt; unter Wayland kennt ein Programm die Lage seines Fensters nicht,
dann fehlt sie dem Baum. Wer VoiceOver oder Orca hat, ist die Abnahme. Die
Schreibmarke in einem Textfeld wird noch nicht zeichenweise gemeldet (der
Inhalt schon). Das `ui`-Modul (Immediate Mode) und der Web-Bau melden
nichts.

```basic
IMPORT "gui"
SCREEN(480, 320, "Ansage", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Formular", 10, 10, 440, 280)
DIM name AS GUI_WIDGET : name = GUI_LABEL(w, "Name", 10, 12)
DIM feld AS GUI_WIDGET : feld = GUI_TEXTINPUT(w, 70, 8, 220, 26)
DIM ok AS GUI_WIDGET : ok = GUI_BUTTON(w, "Speichern", 10, 50, 120, 32)
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(ok) THEN GUI_ANNOUNCE("Gespeichert: " + GUI_TEXT(feld))
    CLS(0) : GUI_DRAW() : FLIP()
WEND
```

## Textbereich bedienen wie eine Liste

Seit 2026-09-23 kann der Textbereich, was man von jedem Editor erwartet:

* **Doppelklick** wählt das Wort (Buchstaben, Ziffern, `_`, `$` —
  Drachenhauch-Namen wie `name$` bleiben ganz), **Dreifachklick** die Zeile
  samt Umbruch. Ziehen danach zieht die Auswahl nicht wieder zusammen.
* **Rechtsklick** setzt die Schreibmarke an die Stelle, damit ein
  Kontextmenü („Ausschneiden“, „Zur Definition“) sich auf sie bezieht. Trifft
  er die bestehende Auswahl, bleibt sie. Die Nummernspalte gehört weiter dem
  Haltepunkt (`GUI_TEXTAREA_GUTTER_CLICKED`).
* **Rollbalken** rechts im Innenabstand, sobald der Text nicht hineinpasst:
  Griff ziehen, Klick in die Rinne springt dorthin. Er liegt über keinem
  Zeichen, und die Schreibmarke zieht die Ansicht danach nicht zurück.
* Das **Mausrad** rollt weich (drei Zeilen je Schritt, siehe
  [Übergänge](#übergänge)).

Das einzeilige **Textfeld** (`GUI_TEXTINPUT`) kann dasselbe mit der Maus:
Doppelklick wählt das Wort, Dreifachklick alles, ein Rechtsklick setzt die
Marke und lässt eine getroffene Auswahl stehen. Im Passwortfeld wählt schon
der Doppelklick alles — Wortgrenzen verrieten, wo ein Leerzeichen steht.

## Fett, kursiv, unterstrichen im Textbereich

Ein Textbereich kann seine Zeichen einzeln formen — für Notizen, Briefe,
Beschreibungen. Überschriften und Listen gehören nicht dazu; wer die will,
zeigt den Text mit `GUI_RICHTEXT` an.

| Befehl | Wirkung |
|---|---|
| `GUI_TEXTAREA_SET(ta, "formatiert", 1)` | schaltet die Formate ein (0 = aus, die Formate fallen weg) |
| `GUI_TEXTAREA_STYLE(ta, style$[, on])` | Stil auf die Auswahl setzen (`on` = TRUE, Vorgabe) oder wegnehmen; ohne Auswahl gilt er für das nächste Getippte |
| `GUI_TEXTAREA_GET_STYLE$(ta)` | was für die ganze Auswahl gilt, ohne Auswahl der Stil des nächsten Getippten (`"normal"`, `"fett+kursiv"` ...) |
| `GUI_TEXTAREA_MARKDOWN$(ta)` | der Text samt Formaten als Markdown |
| `GUI_TEXTAREA_SET_MARKDOWN(ta, md$)` | Text aus Markdown setzen (schaltet die Formate ein) |

Die Stil-Wörter sind die von `TEXT_STYLE`: `fett`, `kursiv`,
`unterstrichen`, `durchgestrichen`, verbunden mit `+`.

Mit der Tastatur: **Strg+B** fett, **Strg+I** kursiv, **Strg+U**
unterstrichen — auf die Auswahl (tragen alle Zeichen den Stil schon, geht er
weg), ohne Auswahl für das, was man als Nächstes tippt, bis die Marke
woanders hinwandert. Getippter Text setzt sonst den Stil des Zeichens davor
fort. Eine Formatänderung ist ein eigener Schritt für Strg+Z/Strg+Y. Hat ein
Menü dieselbe Taste als Kürzel, gewinnt das Menü.

Das Markdown: `**fett**`, `*kursiv*`, `***beides***`, `~~durch~~`,
`<u>unter</u>`; ein Rückstrich nimmt das nächste Zeichen wörtlich (`\*`).
`GUI_TEXT` liefert weiter den schlichten Text, `GUI_SET_TEXT` setzt
ungeformt. In der `.dhform` steht ein formatierter Textbereich mit
`formatiert` und `markdown`.

```basic
GUI_TEXTAREA_SET(notiz, "formatiert", 1)
GUI_TEXTAREA_SET_MARKDOWN(notiz, "Ein **wichtiger** Punkt")
' ... der Nutzer schreibt und formt ...
WRITEALL("notiz.md", GUI_TEXTAREA_MARKDOWN$(notiz))
```

Gezeichnet werden die Formate **nachgebildet** auf der Schrift des Feldes
(zweiter Zug für fett, geschert für kursiv) — ein echter fetter Schnitt wäre
breiter, und Schreibmarke, Auswahl und Klick messen am ungeformten Text.

## Das `TEXTAREA` als Code-Feld

Ein mehrzeiliges Textfeld wird mit vier Einstellungen und einer Einfärbung zu
einem brauchbaren Code-Feld.

| Funktion | Wirkung |
|---|---|
| `GUI_TEXTAREA_SET(ta, key$, value)` | `zeilennummern`, `aktive_zeile`, `tab_fuegt_ein`, `tabbreite`, `umbruch`, `auto_einzug`, `einzugslinien` (ein feiner Strich je Einrückungsstufe, unter dem Text; die erste Stufe bleibt frei, sie läge am linken Rand), `kopfzeilen` (mitlaufende Blockköpfe, höchstens n: ist die Kopfzeile eines Blocks aus `GUI_TEXTAREA_FOLDABLE` oben hinausgerollt, steht sie angeheftet; ein Klick springt hin, 0 = aus), `hinweise_klickbar` (Hinweise nehmen Klicks an, siehe `GUI_TEXTAREA_HINT_CLICKED`) |
| `GUI_TEXTAREA_SPANS(ta, starts, lengths, colors)` | Zeichen `start … start+laenge` in `farbe` zeichnen |
| `SYNTAX_SPANS(source$)` → (starts, laengen, arten) | Drachenhauch-Quelltext zerlegen |
| `GUI_TEXTAREA_VIEW(ta)` → (erste_zeile, zeilen, start_zeichen, laenge_zeichen) | welcher Ausschnitt ist gerade zu sehen? |
| `GUI_TEXTAREA_GET_VIEW(ta)` → (erste_zeile, zeilen, start_zeichen, laenge_zeichen) | wie `GUI_TEXTAREA_VIEW`, die erste Zeile aber ab 1 wie bei `GUI_TEXTAREA_GOTO` |
| `GUI_TEXTAREA_CURSOR(ta)` → (zeile, spalte) | wo die Schreibmarke steht (ab 1, in Zeichen) |
| `GUI_TEXTAREA_CARET_XY(ta)` → (x, y, hoehe) | wo die Schreibmarke auf dem Bildschirm steht, in logischen Punkten wie `GUI_WINDOW_SET_BOUNDS` (auch ohne Fokus) -- fuer eine Vorschlagsliste an der Marke; (-1, -1, 0), wenn das Feld nicht zu sehen ist |
| `GUI_TEXTAREA_POS_AT(ta, x, y)` → (zeile, spalte) | welches Zeichen unter dem Bildschirmpunkt liegt (ab 1; dieselbe Rechnung wie der Klick). (0, 0) neben dem Text: ausserhalb, in der Nummernspalte, unter der letzten Zeile, hinter dem Zeilenende -- fuer Tooltips beim Ueberfahren und Strg+Klick |
| `GUI_TEXTAREA_GOTO(ta, line[, column])` | Marke setzen, Auswahl aufheben, den Ausschnitt so rollen, dass die Zeile in der Mitte steht |
| `GUI_TEXTAREA_HINTS(ta, lines, texts [, color])` | Text gedaempft hinter das Ende von Zeilen (ab 1) setzen, etwa die Werte der Variablen im Debugger-Halt; folgt seiner Zeile wie eine Marke, leere Listen loeschen, `GUI_SET_TEXT` auch. `color` darf ein Feld sein, eine je Hinweis (`-1` = gedaempft) |
| `GUI_TEXTAREA_HINT$(ta, line)` | der Hinweis hinter einer Zeile (ab 1), "" ohne -- nach dem Mitwandern beim Tippen, so wie er gezeichnet wird |
| `GUI_TEXTAREA_HINT_COUNT(ta)` | wie viele Zeilen einen Hinweis tragen |
| `GUI_TEXTAREA_SCROLL(ta, line)` | den Ausschnitt rollen, sodass die Zeile oben steht -- ohne die Marke zu bewegen, wie das Mausrad (fuer eine Uebersichtskarte) |
| `GUI_TEXTAREA_SELECT(ta, line1, column1, line2, column2)` | einen Bereich markieren, Marke am Ende |
| `GUI_TEXTAREA_SELECTION$(ta)` → STRING | der markierte Text |
| `GUI_TEXTAREA_SELECTION_RANGE(ta)` → (z1, s1, z2, s2) | Anfang und Ende der Auswahl (ab 1, geordnet); ohne Auswahl steht die Marke an beiden Enden — damit weiß ein Editor, WELCHE Zeilen er einrücken oder auskommentieren soll |
| `GUI_TEXTAREA_INSERT(ta, text$)` | ersetzt die Auswahl bzw. fügt an der Marke ein — ein eigener Undo-Schritt, `GUI_ON_CHANGE` feuert wie beim Tippen |
| `GUI_TEXTAREA_MARKS(ta, lines, colors)` | Marken je Zeile: ein Punkt in der Nummernspalte und ein Farbhauch über der Zeile — Haltepunkte, die angehaltene Zeile, Fehlerzeilen. Ersetzt alle bisherigen, zwei leere Felder löschen; wird im Feld bearbeitet, wandern sie mit ihrer Zeile |
| `GUI_TEXTAREA_LINE_COLORS(ta, lines, colors, opacity = 0.25)` | ein Farbband hinter ganzen Zeilen (Zeilen ab 1) -- etwa ein Profil als Wärme im Code; die Farbe gilt wie überall (Deckkraft 0 = deckend), mal `opacity`, damit der Text lesbar bleibt; getrennt von den Marken, wandert mit seiner Zeile, leere Listen löschen |
| `GUI_TEXTAREA_LINE_COLOR_GET(ta, line)` | die Farbe des Bands hinter der Zeile, wie es gezeichnet wird (Deckkraft im obersten Byte, mit `opacity` verrechnet), -1 ohne Band |
| `GUI_TEXTAREA_LINE_COLORS_GET(ta)` | die Zeilen der Zeilenfarben, wie sie jetzt stehen (in der Reihenfolge des Setzens) |
| `GUI_TEXTAREA_MARKS_GET(ta)` | die Zeilen der Marken, wie sie jetzt stehen (ARRAY OF INTEGER, in der Reihenfolge des Setzens) -- so erfährt ein Programm, wohin sein Haltepunkt beim Tippen gerutscht ist |
| `GUI_TEXTAREA_BACKGROUND(ta, image, opacity = 0.1)` | ein Bild schwach hinter den Text legen: eingepasst in den Innenbereich, mittig, rollt nicht mit. Deckkraft 0..1, `image` < 0 nimmt es weg -- die IDE legt so den Schriftzug hinter den Code |
| `GUI_TEXTAREA_SQUIGGLES(ta, starts, lengths, colors)` | Wellenlinien unter Zeichen-Abschnitten (Start ab 0, Laenge in Zeichen, 0 = ein kurzes Stueck an der Stelle) -- Fehler und Warnungen dort, wo sie stehen. Ersetzt alle bisherigen, leere Felder loeschen; eine Aenderung am Text nimmt sie weg wie die Farbabschnitte |
| `GUI_TEXTAREA_SWATCHES(ta, starts, lengths, colors)` | Farbfelder: ein kleines Quadrat hinter dem Stueck. Welche Stelle im Text eine Farbe MEINT, weiss nur der Aufrufer -- die IDE sucht `&H`-Literale |
| `GUI_TEXTAREA_GUTTER_CLICKED(ta [, key])` → INTEGER | welche Zeile (ab 1) in diesem Bild in der Nummernspalte angeklickt wurde, 0 = keine; `key` 0 = links (Vorgabe), 1 = rechts. Gilt ein Bild lang wie `GUI_CLICKED`; ein Linksklick dort setzt die Schreibmarke NICHT, der Faltpfeil klappt weiter um. Fuer Haltepunkte und Lesezeichen |
| `GUI_TEXTAREA_HINT_CLICKED(ta)` → INTEGER | welcher Hinweis (`GUI_TEXTAREA_HINTS`) in diesem Bild angeklickt wurde: seine Zeile ab 1, 0 = keiner; nur mit `GUI_TEXTAREA_SET(ta, "hinweise_klickbar", 1)` (dann Hand als Zeiger, die Marke bleibt stehen); gilt ein Bild lang |
| `GUI_TEXTAREA_SWATCH_CLICKED(ta)` → INTEGER | welches Farbfeld in diesem Bild angeklickt wurde (-1 = keins); gilt ein Bild lang wie `GUI_CLICKED`, die Schreibmarke bleibt dabei stehen |
| `GUI_TEXTAREA_INDENT_WORDS(ta, start, end, off)` | drei Wortlisten für die Einrückung: die Zeile fängt damit an, sie endet damit, oder das Wort allein in einer Zeile rückt sie zurück (beim Tippen; ein eingefügter Block mit mehreren Zeilen bleibt, wie er ist) |
| `GUI_TABS_CLOSABLE(win, on)` | jeder Reiter bekommt ein Kreuz. Geschlossen wird nichts — die Laufzeit meldet nur, welches getroffen wurde |
| `GUI_TAB_CLOSED(win)` | welcher Reiter in diesem Bild geschlossen werden soll (-1 = keiner). Trifft das Kreuz oder die mittlere Maustaste |
| `GUI_TEXTAREA_TAB_HIT(ta)` | wurde der Tabulator in diesem Bild gedrückt? Nur mit `GUI_TEXTAREA_SET(ta, "tab_meldet", 1)` — dann rückt das Feld nicht ein und sieht nicht nach Abkürzungen, sondern meldet nur |
| `GUI_TEXTAREA_CLOSE_WORDS(ta, openers, closers)` | das Gerüst, das mitwächst: öffnet die Zeile einen Block, setzt der Zeilenumbruch die schließende Zeile gleich mit darunter |
| `GUI_TEXTAREA_SHARE(view, from)` | zweite Ansicht auf denselben Text: `view` zeigt, was in `from` steht (beide im selben Fenster), und was in einer der beiden geändert wird, steht nach `GUI_UPDATE` in der anderen. Jede behält Marke, Ausschnitt und Faltung; eine Marke hinter einer Änderung rückt mit. Der Verlauf liegt beim Besitzer — Strg+Z in der Ansicht nimmt dort zurück. `-1` hebt die Verbindung auf |
| `GUI_TEXTAREA_PAIRS(ta, pairs$)` | Klammern beim Tippen schließen: je zwei Zeichen ein Paar (`"()[]{}"` plus zwei Anführungszeichen), leer = aus. Das öffnende setzt das schließende gleich dahinter, vor einem gleichen schließenden tritt man nur darüber, eine Auswahl wird umschlossen, die Rücktaste zwischen einem leeren Paar nimmt beide. Anführungszeichen paaren sich nicht hinter einem Wort und nicht in einer offenen Zeichenkette; vor einem Wort wird nicht gepaart. Einfügen aus der Zwischenablage geht daran vorbei |
| `GUI_TEXTAREA_ABBREV(ta, words)` | Abkürzungen: steht eines dieser Wörter links der Marke, meldet der Tabulator es, statt einzurücken. Was an seine Stelle kommt, setzt der Aufrufer — die Laufzeit kennt keine Schnipsel |
| `GUI_TEXTAREA_ABBREV_HIT(ta)` → INTEGER | welche Abkürzung der Tabulator in diesem Bild getroffen hat (-1 = keine); gilt ein Bild lang wie `GUI_CLICKED` |
| `GUI_TEXTAREA_SELECT_COLUMNS(ta, z1, s1, z2, s2)` → INTEGER | Spaltenauswahl: ein RECHTECK statt eines Laufs. Jede Zeile bekommt ihre eigene Marke samt Auswahl, getippt wird in allen zugleich; eine zu kurze Zeile bekommt ihre Marke am Ende, statt herauszufallen. Mit der Maus: **Alt gedrückt halten und ziehen**. Liefert die Zahl der Marken |
| `GUI_TEXTAREA_ADD_CARET(ta, line[, column])` → INTEGER | eine weitere Schreibmarke setzen; liefert, wie viele es danach sind. Zwei an derselben Stelle werden zu einer |
| `GUI_TEXTAREA_CARETS(ta)` → INTEGER | wie viele Schreibmarken das Feld gerade hat (mindestens 1) |
| `GUI_TEXTAREA_CLEAR_CARETS(ta)` | zurück auf eine einzige Schreibmarke |
| `GUI_TEXTAREA_FOLDABLE(ta, start_lines, end_lines)` | welche Blöcke sich falten lassen: zwei gleich lange Felder mit Kopfzeile und letzter Zeile. Was ein Block ist, weiß nur das Programm — die Laufzeit kennt hier keine Sprache |
| `GUI_TEXTAREA_FOLD(ta, line[, on])` → BOOLEAN | den engsten faltbaren Block um `line` zuklappen oder aufklappen; ohne `on` umschalten. Liefert, ob danach zugeklappt ist |
| `GUI_TEXTAREA_FOLD_ALL(ta[, closed])` → INTEGER | alles zuklappen (nur die äußeren Blöcke) oder alles aufklappen; liefert die Zahl der zugeklappten |
| `GUI_TEXTAREA_FOLDED(ta, line)` → BOOLEAN | ist die Zeile in einem zugeklappten Block verborgen? |
| `GUI_TEXTAREA_FOLDS(ta)` → ARRAY OF INTEGER | die Kopfzeilen der zugeklappten Blöcke, aufsteigend |
| `GUI_TEXTAREA_FIND(ta, text$[, from_line[, from_column[, exact]]])` → (zeile, spalte) | nächster Treffer ab der Stelle, `(-1, -1)` wenn keiner; ohne `exact` ohne Rücksicht auf Groß/Klein. Kein Umlauf — am Ende noch einmal ab `1, 1` suchen |

```basic
DIM ta AS GUI_WIDGET
ta = GUI_TEXTAREA(win, 12, 12, 650, 300)
GUI_TEXTAREA_SET(ta, "zeilennummern", 1)
GUI_TEXTAREA_SET(ta, "aktive_zeile", 1)
GUI_TEXTAREA_SET(ta, "tab_fuegt_ein", 1)

' Einfärben -- nach jeder Änderung neu
DIM starts AS ARRAY OF INTEGER
DIM laengen AS ARRAY OF INTEGER
DIM arten AS ARRAY OF STRING
(starts, laengen, arten) = SYNTAX_SPANS(GUI_TEXT(ta))
DIM farben[LEN(starts)] AS INTEGER
DIM i AS INTEGER
FOR i = 0 TO LEN(starts) - 1
    farben[i] = &HD8E4F0
    IF arten[i] = "kommentar" THEN farben[i] = &H6A8A5A
    IF arten[i] = "text" THEN farben[i] = &HE0A060
    IF arten[i] = "zahl" THEN farben[i] = &HD07070
    IF arten[i] = "schluessel" THEN farben[i] = &H2BC4E8
NEXT
GUI_TEXTAREA_SPANS(ta, starts, laengen, farben)
```

**Warum getrennt?** `SYNTAX_SPANS` sagt, *was* ein Stück Text ist —
`GUI_TEXTAREA_SPANS` sagt, welche *Farbe* es bekommt. Welche Farbe ein
Kommentar hat, ist eine Frage deines Themas und nicht der Sprache. Und weil
`GUI_TEXTAREA_SPANS` nur Zahlen entgegennimmt, kannst du damit auch etwas ganz
anderes einfärben: Suchtreffer, Fehlerstellen, ein Diff.

Die Arten aus `SYNTAX_SPANS`: `kommentar`, `text`, `zahl`, `schluessel`,
`name`, `operator`. Leerraum bekommt keinen Abschnitt und bleibt in der
Grundfarbe.

> **Der Hervorheber ist kein Lexer.** Er sieht halb getippten Text (`"abc`
> ohne schließendes Anführungszeichen, `IF x THE`) und stellt ihn trotzdem
> dar, statt abzubrechen. Eine offene Zeichenkette endet für ihn am
> Zeilenende — sonst färbte ein einzelnes Anführungszeichen den Rest der
> Datei ein. Die Wortliste teilt er sich mit dem echten Lexer, ein neues
> Schlüsselwort ist also sofort auch hier bekannt.

**`tab_fuegt_ein` ist per Vorgabe AUS.** Sonst käme man in einem Formular aus
dem Textfeld nicht mehr heraus — `TAB` ist dort die Weiter-Taste (siehe
[Bedienung ohne Maus](#bedienung-ohne-maus)). Ist der Schalter an, rückt der
Tabulator bis zur **nächsten Spalte** ein, nicht stur um `tabbreite`
Zeichen; mitten in der Zeile getippt stünde die Einrückung sonst schief.

> **`GUI_SET_TEXT` löscht die Abschnitte.** Sie gehörten zum alten Text; sie
> stehen zu lassen färbte den neuen nach den Positionen des alten. Nach jedem
> `GUI_SET_TEXT` also neu einfärben. Beim **Tippen** hinkt die Einfärbung
> naturgemäß hinterher, bis dein Programm sie erneuert — Abschnitte, die über
> das Textende hinausragen, werden beim Zeichnen abgeschnitten und sind
> unschädlich.

Vollständiges Beispiel: [`examples/184_codefeld.dh`](../examples/184_codefeld.dh).

### Marke, Auswahl, Suchen — die Befehle einer Entwicklungsumgebung

Mit den sechs Befehlen oben baut ein Programm Suchen/Ersetzen, „Gehe zu
Zeile“, das Anspringen einer Fehlerzeile und eine Vervollständigung, die den
getippten Wortanfang ersetzt. Die IDE in Drachenhauch (`ide/ide.dh`) benutzt
genau sie:

```basic
' Ersetzen: alle Treffer von vorn
GUI_TEXTAREA_GOTO(ta, 1, 1)
DIM z AS INTEGER
DIM s AS INTEGER
(z, s) = GUI_TEXTAREA_FIND(ta, "alt", 1, 1)
WHILE z >= 0
    GUI_TEXTAREA_SELECT(ta, z, s, z, s + LEN("alt"))
    GUI_TEXTAREA_INSERT(ta, "neu")
    (z, s) = GUI_TEXTAREA_FIND(ta, "alt", z, s + LEN("neu"))
WEND
```

### Große Dateien: nur einfärben, was man sieht

Den **ganzen** Text bei jedem Tastendruck neu zu zerlegen kostet mit der
Dateigröße. Gemessen auf einem Arbeitsrechner, je Anschlag:

| Zeilen | Abschnitte | ganze Datei | nur der sichtbare Ausschnitt |
|---|---|---|---|
| 3.000 | 16.500 | ~26 ms | **0,2 ms** |
| 10.000 | 55.000 | ~88 ms | **0,8 ms** |
| 30.000 | 165.000 | ~272 ms | **2,1 ms** |

Bis etwa 3.000 Zeilen ist der einfache Weg (ganze Datei) völlig in Ordnung —
ein Anschlag kostet dann rund ein Bild. Darüber wird das Tippen zäh.

Der Grund ist nicht das Zeichnen (das kostet konstant ~0,4 ms, weil nur die
sichtbaren Zeilen gezeichnet werden) und auch nicht `SYNTAX_SPANS` (2,4 ms bei
3.000 Zeilen). Es ist die **Schleife im eigenen Programm**, die jede Art auf
eine Farbe abbildet — bei 16.500 Abschnitten. Schon eine `MAP` statt vier
`IF`-Vergleichen halbiert sie.

Ganz weg bekommt man sie mit `GUI_TEXTAREA_VIEW`:

```basic
DIM z0 AS INTEGER
DIM anz AS INTEGER
DIM von AS INTEGER
DIM laenge AS INTEGER
(z0, anz, von, laenge) = GUI_TEXTAREA_VIEW(ta)

DIM teil AS STRING
teil = MID$(GUI_TEXT(ta), von, laenge)      ' nur der sichtbare Ausschnitt
DIM st AS ARRAY OF INTEGER
DIM ln AS ARRAY OF INTEGER
DIM ar AS ARRAY OF STRING
(st, ln, ar) = SYNTAX_SPANS(teil)

DIM fb[LEN(st)] AS INTEGER
DIM i AS INTEGER
FOR i = 0 TO LEN(st) - 1
    st[i] = st[i] + von                     ' Ausschnitt -> ganzer Text
    fb[i] = MAPGETOR(tabelle, ar[i], &HD8E4F0)
NEXT
GUI_TEXTAREA_SPANS(ta, st, ln, fb)
```

Dann hängen die Kosten nur noch an der **Fenstergröße**, nicht an der Datei.
Neu einfärben musst du dafür nicht nur beim Tippen, sondern auch beim
**Scrollen** — `z0` sagt dir, ob sich der Ausschnitt verschoben hat.

> **Warum das nicht nur schneller, sondern auch richtig ist:** Kommentare und
> Zeichenketten enden in Drachenhauch an der **Zeile**. Ein an Zeilengrenzen
> geschnittener Ausschnitt kann darum nicht mitten in einem Gebilde anfangen.
> Bei einer Sprache mit Blockkommentaren wäre genau das die Falle — dort
> müsste man wissen, in welchem Zustand die erste sichtbare Zeile beginnt.

Der Rest an Kosten (0,2 → 2,1 ms über die drei Größen) ist das Kopieren des
Textes durch `GUI_TEXT` und `MID$`. Das wächst weiter mit der Datei, ist aber
billig genug, um nicht aufzufallen.

## Farbwähler und Datumswähler

Zwei Widget-Arten, die eine Oberfläche oft braucht und die man sonst von Hand
nachbauen müsste.

| Funktion | Wirkung |
|---|---|
| `GUI_COLORPICKER(win, x, y, w, h)` → GUI_WIDGET | Sättigungs-/Helligkeitsfeld plus Ton-Streifen |
| `GUI_GET_PICKED_COLOR(picker)` → INTEGER | gewählte Farbe (`0xRRGGBB`) — bisher `GUI_PICKED_COLOR` |
| `GUI_SET_PICKED_COLOR(picker, color)` | Farbe setzen |
| `GUI_DATEPICKER(win, x, y, w, h)` → GUI_WIDGET | Monatsgitter mit Blätterpfeilen |
| `GUI_DATEFIELD(win, x, y, w, h)` → GUI_WIDGET | Datumsfeld: zeigt das Datum und klappt beim Klick (Leertaste, F4, Alt+Ab) den Monat auf; ein Tag übernimmt, ESC klappt nur zu, Enter gilt zugeklappt dem Formular -- sonst wie GUI_DATEPICKER |
| `GUI_GET_DATE$(picker)` → STRING | gewähltes Datum als `JJJJ-MM-TT` — bisher `GUI_DATE` |
| `GUI_SET_DATE(picker, date$)` | Datum setzen |
| `GUI_COLORPICKER_SET(picker, key$, value)` | `alpha` (0/1) — Deckkraft-Streifen zeigen |
| `GUI_COLORPICKER_GET(picker, key$)` | Zahl | liest jede Einstellung von `GUI_COLORPICKER_SET` zurück (Schalter als 1/0) |
| `GUI_DATEPICKER_SET(picker, key$, value)` | `wochenbeginn` (0 = Montag … 6 = Sonntag) |
| `GUI_DATEPICKER_GET(picker, key$)` | Zahl | liest jede Einstellung von `GUI_DATEPICKER_SET` zurück (Schalter als 1/0) |
| `GUI_DATE_RANGE(picker, from$, to$)` | erlaubter Bereich (leerer Text = keine Grenze) |

Beide melden Änderungen über `GUI_ON_CHANGE`.

```basic
DIM waehler AS GUI_WIDGET
waehler = GUI_COLORPICKER(win, 16, 36, 320, 230)
GUI_SET_PICKED_COLOR(waehler, &H3FA9F5)

DIM kalender AS GUI_WIDGET
kalender = GUI_DATEPICKER(win, 366, 36, 410, 286)
GUI_SET_DATE(kalender, "2026-08-30")

' ... pro Bild:
BOX(20, 300, 200, 340, GUI_PICKED_COLOR(waehler))
TEXT(20, 350, "Termin am " + GUI_DATE(kalender), WEISS)
```

**Das Datumsformat ist `JJJJ-MM-TT`** — dasselbe, das `DATE$()` liefert. Zwei
Datumsformate im selben System wären eine Stolperfalle. Ein neuer Wähler zeigt
**heute**; ein leerer Kalender wäre eine unnötige Frage an den Benutzer.
Unsinn wird abgelehnt, auch der 29. Februar in einem Jahr, das keines ist.

**Ohne Maus:**

| Taste | Farbwähler | Datumswähler |
|---|---|---|
| `←` `→` | Sättigung | ein Tag |
| `↑` `↓` | Helligkeit | eine Woche |
| `BILD ↑` `BILD ↓` | Farbton | ein Monat |
| `POS1` `ENDE` | Deckkraft (nur mit `alpha`) | — |
| `UMSCHALT` dazu | feinere Schritte | ein **Jahr** statt ein Monat |

> **Der Farbton wird mitgeführt, nicht zurückgerechnet.** Bei Schwarz ist er
> unbestimmt (jeder Ton ergibt Schwarz), bei Grau die Sättigung. Ein Wähler,
> der nur die RGB-Farbe behält, verliert ihn genau dort — der Zeiger springt
> beim Herunterziehen auf Schwarz nach links, und beim Aufhellen kommt Rot
> zurück statt der Farbe, die man gewählt hatte. Deshalb speichert das Widget
> HSV; `GUI_PICKED_COLOR` rechnet erst beim Abruf um.

> **Beim Blättern klemmt der Tag.** Der 31. Januar plus ein Monat ist der
> letzte Februartag, nicht der 3. März — sonst liefe der Wähler beim
> Durchblättern langsam nach vorne davon.

Ein Klick auf einen Tag des Nachbarmonats (die matten Zahlen am Rand)
blättert dorthin. Farbe und Datum überleben `GUI_SAVE`/`GUI_LOAD` — in der
`.dhform` stehen sie als `"#RRGGBB"` und `"JJJJ-MM-TT"`, also lesbar.

### Deckkraft

`GUI_COLORPICKER_SET(picker, "alpha", 1)` blendet einen zweiten Streifen ein.
`GUI_PICKED_COLOR` liefert dann `0xAARRGGBB` statt `0xRRGGBB`:

```basic
GUI_COLORPICKER_SET(waehler, "alpha", 1)
GUI_SET_PICKED_COLOR(waehler, &HC03FA9F5)     ' halb durchscheinendes Blau
```

Ohne den Schalter bleibt es bei sechs Stellen — Programme, die den Wähler
schon benutzen, bekommen unverändert das, was sie erwarten.

> **Die Deckkraft geht von 1 bis 255, nicht von 0.** Ein oberstes Byte von `0`
> liest die Laufzeit als **deckend** — so bleiben die alten 24-Bit-Farben
> (`&Hrrggbb`) undurchsichtig. Für „praktisch unsichtbar" ist `1` der kleinste
> Wert; was ganz weg soll, zeichnet man einfach nicht.

Der Streifen liegt auf einem **Schachbrett**: ohne das sähe man dem Verlauf
nicht an, wo er durchsichtig wird.

### Grenzen und Wochenbeginn

```basic
' Keine Termine in der Vergangenheit
GUI_DATE_RANGE(kalender, DATE$(), "")          ' leer = keine Obergrenze
GUI_DATEPICKER_SET(kalender, "wochenbeginn", 6) ' Woche ab Sonntag
```

Gesperrte Tage werden **matter** gezeichnet als die des Nachbarmonats (der
eine ist erreichbar, der andere nicht) und nehmen weder Klick noch Taste an.
Ein bereits gesetztes Datum außerhalb wird beim Setzen der Grenzen sofort
hereingezogen — sonst stünde im Feld ein Wert, den der Wähler selbst nicht
mehr zulässt.

Im Kopf blättern **vier** Bereiche: `‹‹` ein Jahr zurück, `‹` einen Monat
zurück, `›` und `››` entsprechend vorwärts. Mit der Tastatur ist
`UMSCHALT`+`BILD ↑`/`BILD ↓` der Jahressprung — ohne ihn bräuchte man bis
1985 rund fünfhundert Klicks.

### Farbe als Text

Zwei Kern-Builtins (kein `IMPORT` nötig), die es vorher nicht gab:

| Funktion | Wirkung |
|---|---|
| `COLOR_HEX$(color)` → STRING | `"#RRGGBB"`, mit Deckkraft `"#AARRGGBB"` |
| `COLOR_FROM_HEX(text$)` → INTEGER | `#RGB`, `#RRGGBB`, `#AARRGGBB` — mit oder ohne `#`, auch `0x`/`&H` |

Ohne sie **kann ein Programm Hex-Text gar nicht in eine Farbe wandeln**:
`VAL("&HFF8800")` liefert `0`, und `&H`-Literale gibt es nur im Quelltext,
nicht zur Laufzeit. Damit ließ sich weder eine Farbe aus einer
Einstellungsdatei lesen noch eine eingetippte übernehmen.

Die Kurzform verdoppelt jede Ziffer wie im Web: `#F80` = `#FF8800`. Ist die
Deckkraft `0` (also deckend), lässt `COLOR_HEX$` sie weg — sonst stünde vor
jeder gewöhnlichen Farbe ein sinnloses `00`.

Beispiel: [`examples/186_farbe_und_datum.dh`](../examples/186_farbe_und_datum.dh).

## Eigene Schrift

**Ohne eigene Schrift nimmt die gui die eingebaute Sans** (DejaVu Sans) in
der Textgröße des Programms -- nicht die Pixelschrift von raylib, die nach
einem Heimcomputer aussieht. Dasselbe gilt für das Modul `ui` und die
Diagramme (`chart`). `TEXT` und die übrigen Zeichenbefehle bleiben
bei der Pixelschrift; ein Spiel sieht also aus wie bisher. Wer die
Pixelschrift auch in der gui will (Retro-Werkzeug), schreibt
`GUI_FONT(-1)`. Hat das Programm mit `SETFONT` eine Schrift gesetzt, folgt
die gui ihr wie bisher.

Eine andere Schrift ist schnell gesetzt. Zwei Zeilen genügen, und
sie gilt für **alles** — Fenstertitel, Beschriftungen, Knöpfe, Eingabefelder,
Code-Feld, Zeilennummern:

```basic
DIM mono AS INTEGER
mono = LOADFONT("C:/Windows/Fonts/consola.ttf", 18)
SETFONT(mono)                  ' ab hier zeichnet alles damit
```

`SETFONT` setzt die **aktive** Schrift, und jedes Widget ohne eigene Schrift
folgt ihr. Für ein Code-Feld ist eine echte Monospace-Schrift ein spürbarer
Unterschied.

Feiner steuerbar:

| Funktion | Wirkung |
|---|---|
| `FONT_SET(font[, size])` | die aktive Schrift — gilt für die ganze Oberfläche — bisher `SETFONT` |
| `GUI_SET_FONT(widget, font)` | eigene Schrift nur für dieses Widget |
| `GUI_SET_FONT_SIZE(widget, px)` | eigene Größe nur für dieses Widget |
| `GUI_SET_FONT_STYLE(widget, style$)` | fett, kursiv, unterstrichen, durchgestrichen nur für dieses Widget (steht auch in der `.dhform` als `font_style`) |
| `GUI_STYLE_SET(name$, "font", font)` + `GUI_APPLY_STYLE(widget, name$)` | eine Schrift für eine ganze Gruppe |

Für **Pixel-Schrift** aus einem PNG gibt es `LOADFONT_IMAGE(bild, trennfarbe,
erstes_zeichen)`. Die bleibt bewusst ungefiltert (nearest), damit Pixel-Schrift
pixelig bleibt — anders als `LOADFONT` (TTF), das glättet.

> **Die Größe steckt im Handle, und `SETFONT` übernimmt sie.** `LOADFONT(pfad,
> 18)` baut den Zeichensatz *für 18 px*; `SETFONT` setzt damit nicht nur die
> Schriftart, sondern auch die aktive Textgröße auf 18. Wundere dich also
> nicht, wenn nach `SETFONT` alles größer oder kleiner ist als vorher.
> Soll die Oberfläche kleiner sein als die Lade-Größe, sag es gleich mit:
> `SETFONT(schrift, 16)` lädt nichts neu, es zeichnet nur ab jetzt in 16 —
> eine bei 32 geladene Schrift bleibt dabei scharf.
> Dieselbe Schrift in zwei Größen braucht kein zweites Laden: in einer
> anderen Größe gezeichnet, backt die Laufzeit sie in genau dieser Größe nach
> (bis 256 Punkte) -- `GUI_SET_FONT_SIZE`, `GUI_SCALE` und
> `GUI_WINDOW_ZOOM` bleiben scharf. Bis 2026.60 wurde sie skaliert und
> verschwamm.

> **Mit `GUI_SCALE`** (unten) skaliert auch die Schrift mit — du lädst sie also
> in der logischen Größe und bekommst sie auf einem HiDPI-Schirm größer
> gezeichnet.

## Maßstab (hochauflösende Bildschirme)

Alle Maße im `gui`-Modul sind feste Pixel. Auf einem 4K-Bildschirm mit 200 %
Skalierung wird eine Oberfläche, die für 1920×1080 gebaut wurde, damit
halb so groß wie gedacht — lesbar, aber winzig. `GUI_SCALE` löst das:

```basic
IMPORT "gui"
GUI_SCALE(WINDOW_DPI_X())      ' 1.0 normal, 2.0 auf HiDPI/Retina
SCREEN(1600, 1000, "Mein Werkzeug", 1)
' ... ab hier wie immer, in den gewohnten Zahlen
DIM w AS GUI_WINDOW
w = GUI_WINDOW("Formular", 10, 10, 400, 300)
```

Der Faktor (0.5 bis 4.0) multipliziert **jede Länge, die in die GUI
hineingeht**: Fenster- und Widget-Geometrie, Titelleisten- und Zeilenhöhen,
Innenabstände, Spaltenbreiten und die Schriftgröße. Du rechnest also nichts
um — dein Layout bleibt in den Zahlen, in denen du es entworfen hast.

**Nach außen bleibt alles logisch.** `GUI_GET_X`, `GUI_WINDOW_GET_W`,
`GUI_TABLE_GET("zeilenhoehe")` und `GUI_TO_JSON` liefern die Zahlen zurück,
die du hineingegeben hast; `GUI_SET_BOUNDS` nimmt sie genauso entgegen. Ein
gespeichertes `.dhform` beschreibt damit weiterhin das **Layout**, nicht die
Anzeige — sonst würde eine Form bei jedem Öffnen und Speichern um den Faktor
weiterwachsen.

**Zwei Bezugssysteme, beide logisch.** Was IN einem Fenster liegt, zählt
ab dem Fenster: `GUI_GET_X/Y`, `GUI_TOOLBAR_ITEM_X/W`,
`GUI_STATUSBAR_FIELD_X/W`, `GUI_DOCK_RECT` -- so nimmt es `GUI_SET_BOUNDS`.
Was ein Fenster oder Popup platziert, zählt ab dem Schirm wie
`GUI_WINDOW_GET_X`: `GUI_LISTBOX_ITEM_RECT`, `GUI_TABCONTROL_ITEM_RECT`,
`GUI_TABLE_ROW_RECT`, `GUI_TREE_ITEM_RECT`, `GUI_CANVAS_X/Y`,
`GUI_TEXTAREA_CARET_XY` -- so nimmt es `GUI_WINDOW_SET_BOUNDS`.

**Bildschirm-Pixel nehmen nur die Fragen an die Maus:** `GUI_HIT_TEST(x, y)`,
`GUI_WINDOW_AT(x, y)` und `GUI_TEXTAREA_POS_AT(ta, x, y)` beantworten eine
Frage über den Bildschirm und nehmen deshalb Pixel, so wie `MOUSEX()` sie
liefert; dazu die `_SCREEN_`-Formen der Rechtecke und der Zeichenfläche. Wer eigene Zeichenbefehle (`TEXT`, `BOX`, …) neben ein Widget
setzen will, rechnet mit `GUI_SCALE_GET()` um:

```basic
TEXT(GUI_GET_X(feld) * GUI_SCALE_GET(), y, "Pflichtfeld", ROT)
```

> **`GUI_SCALE` muss vor dem ersten Fenster kommen.** Danach ist es ein
> Fehler. Schon angelegte Widgets nachträglich umzurechnen ginge nur
> näherungsweise — jede Runde brächte neue Rundungsfehler, und eine halb
> skalierte Oberfläche wäre schlimmer als eine klare Absage. Wer den Maßstab
> zur Laufzeit umstellen will (Einstellungsdialog), baut die Oberfläche nach
> `GUI_RESET` neu auf.



## Lichtstreif

`GUI_WINDOW_GLOW(win)` lässt einen Lichtstreif über ein Fenster ziehen --
ein weicher, warmer Schein mit einer hellen Linie in der Mitte, additiv
über den Widgets (aber unter aufgeklappten Menüs und Klapplisten), und der
Rahmen leuchtet auf, wo der Streif gerade ist. Er fährt weich an und aus
und blendet an den Enden ein und aus, damit er nicht am Rand aufploppt.

```basic
GUI_WINDOW_GLOW(win)                          ' einmal, warm, 1,2 s
GUI_WINDOW_GLOW(win, RGB(120, 200, 255), 800) ' kühl und schneller
GUI_WINDOW_GLOW_SET(win, "richtung", "oben")  ' von unten nach oben
GUI_WINDOW_GLOW_SET(win, "pause", 3000)       ' alle drei Sekunden wieder
GUI_WINDOW_GLOW(win)
```

Drei **Arten** (`GUI_WINDOW_GLOW_SET(win, "art", ...)`):

| Art | Wirkung |
|---|---|
| `streif` (Vorgabe) | ein Band quer über das Fenster, wie oben beschrieben |
| `lampe` | wie eine Taschenlampe: das Fenster dunkelt leicht ab, ein warmer Lichtkegel mit weichem Rand zieht im flachen Bogen darüber, der Text darin wird heller |
| `rahmen` | Streiflicht: eine schräge Lichtkante zieht flach darüber, und jede Kante, die sie kreuzt -- Fensterrahmen, Rahmen der Widgets --, blitzt kurz auf; der Inhalt bekommt nur einen schwachen Schimmer, abgedunkelt wird nichts |

Der weiche Rand von Lampe und Rahmen ist ein eigener Zeichenbefehl der
Laufzeit (ein Fächer aus Dreiecken mit Farbe je Ecke), darum ohne sichtbare
Stufen.

Farbe `-1` ist die Akzentfarbe des Themas. `breite` ist ein Anteil der
Fensterbreite (bzw. -höhe bei `oben`/`unten`, Vorgabe 0,35), `staerke`
0..1 (Vorgabe 0,55). Die Zeit läuft mit `DELTA()` -- ohne echte Uhr fest
1/60 s --, ein Bild zeigt also immer dieselbe Stelle. Je Bild geht er
höchstens 50 ms weiter: hängt ein Bild, bleibt der Streif kurz stehen und
zieht dann weiter, statt ein Stück zu überspringen. Ein zweiter Aufruf
von `GUI_WINDOW_GLOW` beginnt von vorn. Die IDE zeigt ihn beim Start und
wenn ein Programm losgeht.

## Rechtschreibung

```basic
IMPORT "gui"
SCREEN(640, 300, "Notiz", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Notiz", 0, 0, 640, 300)
DIM text AS GUI_WIDGET : text = GUI_TEXTAREA(w, 10, 10, 610, 240)
GUI_TEXTAREA_SET(text, "umbruch", 1)
DIM buch AS INTEGER : buch = SPELL_SYSTEM("de")
GUI_SPELL(text, buch)
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    CLS(&H101820)
    GUI_DRAW()
    FLIP()
WEND
```

Ein Textfeld oder Textbereich mit `GUI_SPELL` zieht eine rote Welle unter
jedes Wort, das das Wörterbuch nicht kennt. Geprüft wird eine kurze Pause
(0,3 s) nach der letzten Änderung, nicht bei jedem Anschlag -- sonst stünde
unter jedem halb getippten Wort eine Welle. Bis dahin wandern die alten
Wellen mit dem Text, die im geänderten Stück fallen weg. Ein Rechtsklick auf
ein falsches Wort öffnet ein Menü mit Vorschlägen und „ignorieren“, an der
Schreibmarke Umschalt+F10; es geht einem Kontextmenü des Programms vor. Ein
gewählter Vorschlag ist ein eigener Schritt für Strg+Z und meldet sich wie
getippter Text (`on_change`). Ein Passwortfeld prüft nie.

Das Wörterbuch kommt aus dem System oder aus Dateien. Unter Windows ist
`SPELL_SYSTEM` die Rechtschreibprüfung von Windows mit den dort
installierten Sprachen; unter Linux und macOS sind es Hunspell-Wörterbücher
(`.dic` + `.aff`) aus `~/.local/share/hunspell`, `/usr/share/hunspell` und
`/usr/share/myspell` (unter Linux etwa das Paket `hunspell-de-de`). Die
Umgebungsvariable `DHRT_DICTIONARIES` nennt eigene Ordner und geht auf
jedem System vor -- dann nimmt auch Windows die Dateien. `SPELL_LOAD` lädt
ein Hunspell-Wörterbuch direkt, etwa eines, das ein Programm mitbringt oder
das von LibreOffice (`share/extensions/dict-de/de_DE_frami.dic`). Den
Zeichensatz sagt die Zeile `SET` der `.aff` (UTF-8, ISO8859-1, KOI8-R …).

Die Befehle ohne Fenster gehen auch in einem Konsolenprogramm:

| Befehl | Was er tut |
|---|---|
| `SPELL_SYSTEM(language$)` | Wörterbuch des Systems für eine Sprache („de-DE“, „en-US“; „de“ nimmt das erste deutsche) -> Handle |
| `SPELL_LOAD(dic$ [, aff$])` | Hunspell-Wörterbuch aus Dateien (ohne `aff$` die `.aff` daneben) -> Handle |
| `SPELL_LANGUAGES()` | Sprachen, für die `SPELL_SYSTEM` ein Wörterbuch hat |
| `SPELL_LANGUAGE$(dictionary)` | Sprache eines Wörterbuchs |
| `SPELL_CHECK(dictionary, word$)` | Ist das Wort richtig geschrieben? |
| `SPELL_SUGGEST(dictionary, word$ [, max])` | Vorschläge für ein Wort (Vorgabe höchstens 8) |
| `SPELL_IGNORE(dictionary, word$)` | Wort gilt für den Rest des Laufs als richtig |
| `SPELL_ERRORS(dictionary, text$)` | Falsche Wörter eines Textes als TUPLE (Anfänge, Längen) in Zeichen ab 0 |
| `SPELL_FREE(dictionary)` | Wörterbuch freigeben; Felder, die damit prüfen, hören auf |
| `GUI_SPELL(field, dictionary)` | Textfeld oder Textbereich mit diesem Wörterbuch prüfen, -1 schaltet ab |
| `GUI_SPELL_COUNT(field)` | Wie viele Wörter gerade als falsch markiert sind |

Ein Wort sind Buchstaben, dazu ein Apostroph zwischen zwei Buchstaben;
einzelne Buchstaben, Zahlen und Adressen (`https://…`, `www.…`, `name@ort`)
prüft der Hunspell-Weg nicht, und „bzw.“ oder „Lese- und“ sucht er samt
Punkt oder Strich. Die Prüfung von
Windows zerlegt selbst und kennt dabei auch doppelte Wörter.

## Rechts nach links

```basic
IMPORT "gui"
SCREEN(640, 260, "Gruß", 1)
GUI_FONT(LOADFONT("sans", 28), 18)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Gruß", 0, 0, 640, 260)
DIM text AS GUI_WIDGET : text = GUI_TEXTAREA(w, 10, 10, 610, 160)
GUI_SET_TEXT(text, "مرحبا بالعالم 123" + CHR$(10) + "שלום עולם (abc)")
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    CLS(&H101820)
    TEXT(20, 200, "Hallo שלום Welt", WHITE)
    GUI_DRAW()
    FLIP()
WEND
```

Hebräisch und Arabisch stehen so da, wie man sie liest: ein Stück von
rechts nach links wird umgedreht, Arabisch verbunden (jeder Buchstabe in
seiner Form am Anfang, in der Mitte, am Ende oder allein, Lam und Alef als
eine Ligatur), Klammern werden gespiegelt, Ziffern bleiben in ihrer
Reihenfolge. Das gilt für jeden Text, den die Laufzeit zeichnet --
`TEXT`, Beschriftungen, Knöpfe, Listen, Tabellen, Menüs -- und für das
Messen (`TEXT_WIDTH`, Umbruch). Die Richtung einer Zeile bestimmt ihr
erstes starkes Zeichen (Unicode-Bidi-Algorithmus, UAX 9); die
Steuerzeichen LRM/RLM, LRE/RLE/PDF, LRO/RLO und die Isolate wirken und
werden nicht gezeichnet.

Textfeld und Textbereich bearbeiten solchen Text so, wie man es erwartet:
ein Klick trifft das Zeichen, das dort steht, die Schreibmarke steht an
der Stelle, an der weitergeschrieben wird, und eine Auswahl über
gemischten Text sind mehrere Stücke. In einer Zeile, die als Ganzes von
rechts nach links steht, tauschen die Pfeiltasten: links heißt dort im
Text weiter. `GUI_TEXTAREA_POS_AT` und `GUI_TEXTAREA_CARET_XY` rechnen
mit der Lage, die man sieht. Gespeichert wird der Text immer in der
Reihenfolge, in der er getippt wurde.

| Befehl | Was er tut |
|---|---|
| `TEXT_VISUAL$(text$ [, direction$])` | Der Text so, wie er dasteht -- für eigene Ausgaben wie Dateien oder Bilder. `direction$` = `auto` (Vorgabe), `ltr` oder `rtl` |
| `GUI_WINDOW_RTL(win, on)` | das ganze Fenster von rechts nach links: die Lage jedes Widgets gespiegelt an der Breite des Fensters, die Menüleiste und die Werkzeugleiste beginnen rechts, Kästchen, Optionen und Schalter tragen ihr Kennzeichen rechts vom Text, ein Regler wächst nach links (Ziehen und Pfeiltasten auch), ein Textfeld oder Textbereich ohne `GUI_SET_ALIGN` steht rechtsbündig, eine Tabelle beginnt mit der ersten Spalte rechts (die Kante zum Ziehen liegt links), ein Baum rückt von rechts ein (der Pfeil nach links klappt auf, umbenannt wird rechts). Bei Baum, Liste, Tabelle und Textbereich steht der Rollbalken links; eine Zeile, breiter als der Textbereich, zeigt ihr Ende rechts und rollt nach links. Eine Liste steht rechtsbündig, Kästchen rechts, Zusatztext links. Das Programm setzt und liest seine Lagen weiter von links (`GUI_GET_X`); Zeichnen, Klick und `GUI_HIT_TEST` gehen über die gespiegelte |
| `GUI_WINDOW_IS_RTL(win)` | steht das Fenster von rechts nach links? |

Indische und südostasiatische Schriften und die Ligaturen einer Schrift
setzt die Textformung ([builtins-grafik.md](builtins-grafik.md#textformung-indische-schriften-und-ligaturen)).
Was (noch) nicht geht: die Ausrichtung folgt nicht der
Richtung -- eine Zeile von rechts nach links steht links, solange
`GUI_SET_ALIGN` nichts anderes sagt (im gespiegelten Fenster steht ein
einzeiliges Textfeld von selbst rechts); in einem gespiegelten Fenster
(`GUI_WINDOW_RTL`) stehen auch Textbereiche rechtsbündig, Tabellen mit der
ersten Spalte rechts und Bäume mit Einrückung von rechts; in einer solchen Zeile eines
Textbereichs fallen Fett, Kursiv und Unterstrichen weg (die Farben der
Einfärbung bleiben); Hinweise am Zeilenende und Farbfelder rechnen weiter
mit der logischen Lage. Das pdf-Modul ordnet nicht -- dort hilft
`TEXT_VISUAL$` vor `PDF_TEXT`.

## Bausteine: Fließlayout, Alt-Buchstaben, Marken

```basic
IMPORT "gui"
SCREEN(760, 480, "Bausteine", 1)
GUI_MNEMONICS(TRUE)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Bausteine", 0, 0, 760, 480)
DIM kacheln AS GUI_WIDGET : kacheln = GUI_LAYOUT(w, "fluss", 10, 10, 330, 200)
GUI_LAYOUT_SET(kacheln, "auswahl", 1)
DIM i AS INTEGER
FOR i = 1 TO 7
    GUI_LAYOUT_ADD(kacheln, GUI_BUTTON(w, "Bild " + STR$(i), 0, 0, 100, 60))
NEXT
DIM lautst AS GUI_WIDGET : lautst = GUI_SLIDER(w, 380, 40, 300, 0, 100, 50)
GUI_SLIDER_SET(lautst, "marken", 5)
GUI_SLIDER_SET(lautst, "einrasten", 1)
GUI_SLIDER_MARK(lautst, 0, "leise")
GUI_SLIDER_MARK(lautst, 100, "laut")
DIM pfad AS GUI_WIDGET : pfad = GUI_LABEL(w, "C:\Projekte\Drachenhauch\beispiele\sehr_langer_name.dh", 380, 100)
GUI_SET_BOUNDS(pfad, 380, 100, 300, 20)
GUI_LABEL_SET(pfad, "kuerzen", "mitte")
DIM sichern AS GUI_WIDGET : sichern = GUI_BUTTON(w, "&Speichern", 380, 140, 0, 0)
DIM ende AS GUI_WIDGET : ende = GUI_BUTTON(w, "&Beenden", 380, 180, 0, 0)
GUI_SIZE_GROUP(sichern, "knoepfe")
GUI_SIZE_GROUP(ende, "knoepfe")
DIM laden AS GUI_WIDGET : laden = GUI_BUSY(w, 380, 230, 32)
DIM kal AS GUI_WIDGET : kal = GUI_DATEPICKER(w, 10, 230, 330, 240)
GUI_DATE_MARK(kal, DATE$())
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(kacheln) THEN PRINT "gewaehlt: " + GUI_TEXT(GUI_LAYOUT_SELECTED(kacheln))
    CLS(0)
    GUI_DRAW()
    FLIP()
WEND
```

**Fließlayout** (`GUI_LAYOUT(win, "fluss", ...)`): die Kinder stehen der Reihe
nach in ihrer eigenen Größe und brechen um, sobald die Zeile voll ist -- wie
Bilder in einer Galerie. Ändert sich die Breite, verteilt es neu. Mit
`GUI_LAYOUT_SET(l, "auswahl", 1)` wählt ein Klick ein Kind (der Klick geht
trotzdem an das Kind weiter); das gewählte bekommt eine getönte Fläche mit
Akzentrand, `GUI_LAYOUT_SELECTED` sagt welches, `GUI_CLICKED(layout)` meldet
die Änderung.

**Alt-Buchstaben** (`GUI_MNEMONICS(TRUE)`): ein `&` im Text markiert den
Buchstaben dahinter, `&&` schreibt ein `&`. Solange Alt gehalten wird, steht
der Buchstabe unterstrichen da; Alt+Buchstabe drückt den Knopf, kippt das
Kästchen oder den Kippschalter, wählt den Radioknopf -- und bei einer
Beschriftung setzt es den Fokus in das Feld dahinter (das nächste bedienbare
Widget, das nach ihr angelegt wurde). Menü-Kürzel gehen vor. Gemessen und
gezeichnet wird ohne `&`, `GUI_TEXT` liefert den Text, wie er gesetzt wurde.
Ohne den Schalter bleibt ein `&` ein Zeichen wie jedes andere.

**Beschriftung:** `kuerzen` setzt ein "..." an das Ende, in die Mitte (für
Pfade) oder an den Anfang, wenn der Text nicht in die Breite passt; der
Hilfetext zeigt dann den ganzen. `auswaehlbar` lässt den Text mit der Maus
markieren (Doppelklick = ein Wort), Strg+C kopiert -- solange kein Textfeld
die Taste hat. Eine markierbare Beschriftung wird nicht gekürzt.

**Regler:** Marken stehen unter dem Regler, beschriftete mit ihrem Text
darunter, der Wert (`wert_zeigen`) über dem Knauf -- dafür braucht der Regler
oben und unten Platz. Mit `einrasten` springt er beim Ziehen zur nächsten
Marke, und die Pfeiltasten gehen von Marke zu Marke.

**Kreisel** (`GUI_BUSY`): zwölf Punkte, der hellste läuft im Kreis. Ein
Kreisel ist ein Fortschritt (`GUI_PROGRESS_SET(k, "kreis", 1)` macht jeden
Fortschritt dazu); ohne `unbestimmt` zeigt er seinen Wert als Ring.

**Datumswähler:** `GUI_DATE_MARK` setzt einen Punkt unter einen Tag -- für
Termine, Feiertage, gefüllte Tage. Die Marken gehören zum Programm, nicht in
die `.dhform`.

**Größengruppen** (`GUI_SIZE_GROUP`): alle Widgets einer Gruppe bekommen das
größte Maß unter ihnen -- gleich breite Knöpfe, Beschriftungen vor Feldern in
mehreren Zeilen, auch über Behälter hinweg. Ein Widget nach Inhalt wird so
gemessen, eines mit fester Größe nimmt seine Größe beim Eintritt.

**Schriftwahl** (`GUI_FONT_DIALOG`): ein modaler Dialog mit Suchfeld, der
Liste der Systemschriften (vorn die eingebauten `sans`, `serif`, `mono`),
der Größe und einer Vorschau in der gewählten Schrift. Nach der Antwort
(`GUI_ANSWER` 1 = OK) liefert `GUI_FONT_DIALOG_PATH$` den Pfad für
`LOADFONT`, `GUI_FONT_DIALOG_SIZE` die Größe. `DHRT_FONT_DIR` legt den
Ordner fest, den die Liste zeigt (für Prüfungen).

In der `.dhform` stehen `kuerzen`, `auswaehlbar`, die Reglermarken, `kreis`,
die Größengruppe und beim Layout `auswahl`.

## Popover, Toast und Infoleiste

Drei Arten, etwas mitzuteilen oder anzubieten, ohne einen Dialog zu öffnen.
Alle drei liegen über den Fenstern -- auch über dem, was ein Programm in eine
Zeichenfläche malt -- und werden mit der oberen Schicht gezeichnet
(`GUI_DRAW` bzw. `GUI_DRAW_TOP`).

```basic
IMPORT "gui"
SCREEN(700, 450, "Rückmeldung", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Rückmeldung", 0, 0, 700, 450)
DIM knopf AS GUI_WIDGET : knopf = GUI_BUTTON(w, "Ansicht ...", 20, 20, 140, 30)
DIM pop AS GUI_WINDOW : pop = GUI_POPOVER(knopf, 220, 110)
DIM raster AS GUI_WIDGET : raster = GUI_CHECKBOX(pop, "Raster zeigen", 12, 12)
DIM lineale AS GUI_WIDGET : lineale = GUI_CHECKBOX(pop, "Lineale zeigen", 12, 44)
DIM sichern AS GUI_WIDGET : sichern = GUI_BUTTON(w, "Sichern", 180, 20, 120, 30)
GUI_INFOBAR(w, "Die Datei wurde außerhalb geändert.", "warnung", "Neu laden|Behalten")
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_CLICKED(knopf) THEN GUI_POPOVER_SHOW(pop)
    IF GUI_CLICKED(sichern) THEN GUI_TOAST(w, "Gesichert.", "erfolg")
    IF GUI_INFOBAR_ANSWER(w) = 1 THEN GUI_TOAST(w, "Neu geladen.")
    CLS(0)
    GUI_DRAW()
    FLIP()
WEND
```

**Popover:** ein randloses Fenster mit Pfeil, das an einem Widget hängt --
Inhalt wie in jedem Fenster. Er steht auf der gewünschten Seite und weicht
aus, wenn dort der Bildschirm endet. Ein Klick daneben schließt ihn und tut
sonst nichts; auch ein Klick auf das Widget, an dem er hängt, schließt ihn
nur (er ginge sonst im selben Klick wieder auf). ESC schließt ihn vor dem
Abbrechen-Knopf des Fensters. Was der Nutzer so geschlossen hat, meldet
`GUI_POPOVER_CLOSED` ein Bild lang; `GUI_POPOVER_HIDE` meldet nichts. Ein
Popover, der an einem Widget in einem anderen Popover hängt, hält diesen
offen. Ist das Widget nicht mehr zu sehen, geht er zu.

**Toast:** eine Meldung unten in der Mitte des Fensters, mit Sinnbild und
Farbe nach ihrer Art; sie blendet ein, nach ihrer Zeit wieder aus, und ein
Klick nimmt sie gleich weg. Höchstens vier stehen übereinander; eine fünfte
verdrängt die älteste. Ein Bildschirmleser liest die Meldung vor (wie
`GUI_ANNOUNCE`).

**Infoleiste:** oben über dem Inhalt des Fensters (sie verschiebt ihn nicht),
mit Text, bis zu vier Knöpfen und einem Kreuz. Sie bleibt, bis man antwortet;
die Antwort steht ein Bild lang in `GUI_INFOBAR_ANSWER`, danach rollt die
Leiste weg. Ein neues `GUI_INFOBAR` ersetzt die alte. Ein Druck auf die
Leiste erreicht kein Widget darunter.

## Abfragen zu den Settern

Jeder Setter hat seine Abfrage (Regel: fehlt sie, wird sie gebaut). Ein Fenster antwortet auch nach `GUI_WINDOW_FREE`; Bilder und Schriften sind Handles dieses Laufs und stehen nicht in der `.dhform`.

| Befehl | Was es liefert |
|---|---|
| `GUI_GET_WIDGET_FONT(widget)` | die Schrift aus `GUI_SET_FONT`, -1 = die der Oberfläche |
| `GUI_GET_IMAGE(widget)` | das Bild eines `GUI_IMAGE`/`GUI_CARD` (`GUI_SET_IMAGE`), -1 = keins |
| `GUI_GET_TAB(widget)` | der Fensterreiter aus `GUI_SET_TAB`, -1 = auf allen |
| `GUI_TOOLBAR_GET_ICON(tb, entry)` | das Bild eines Eintrags (`GUI_TOOLBAR_SET_ICON`), -1 = keins oder ein Sinnbild |
| `GUI_TOOLBAR_GET_SYMBOL$(tb, entry)` | das eingebaute Sinnbild eines Eintrags, englisch (`"save"`), `""` = keins |
| `GUI_TOOLBAR_GET_TEXT$(tb, entry)` | die Beschriftung eines Eintrags (`GUI_TOOLBAR_SET_TEXT`) |
| `GUI_TOOLBAR_GET_TIP$(tb, entry)` | der Hinweis eines Eintrags (`GUI_TOOLBAR_SET_TIP`) |
| `GUI_MENU_GET_TEXT$(item)` | die Beschriftung eines Eintrags (`GUI_MENU_SET_TEXT`) |
| `GUI_MENU_GET_SHORTCUT$(item)` | das Kürzel eines Eintrags, wie es gesetzt wurde (`GUI_MENU_SET_SHORTCUT`) |
| `GUI_MENU_GET_SYMBOL$(item)` | das eingebaute Sinnbild eines Eintrags, englisch, `""` = keins |
| `GUI_MENU_GET_ICON(item)` | das Bild eines Eintrags (`GUI_MENU_SET_ICON`), -1 = keins oder ein Sinnbild |
| `GUI_ACCORDION_GET_HEIGHT(acc, section)` | die eigene Höhe eines Abschnitts (`GUI_ACCORDION_SET_HEIGHT`), 0 = nach den Kindern |
| `GUI_IS_DRAGGABLE(widget)` | lässt sich das Widget ziehen (`GUI_DRAGGABLE`)? |
| `GUI_WINDOW_GET_TITLE$(win)` | der Titel (`GUI_WINDOW_SET_TITLE`) |
| `GUI_WINDOW_IS_MOVABLE(win)` | lässt sich das Fenster verschieben (`GUI_WINDOW_SET_MOVABLE`)? |
| `GUI_WINDOW_IS_CLOSABLE(win)` | hat das Fenster ein Kreuz (`GUI_WINDOW_SET_CLOSABLE`)? |
| `GUI_WINDOW_IS_RESIZABLE(win)` | lässt sich die Größe ziehen (`GUI_WINDOW_SET_RESIZABLE`)? |
| `GUI_WINDOW_IS_MODAL(win)` | ist das Fenster gerade modal (`GUI_WINDOW_SET_MODAL`)? |
| `GUI_WINDOW_GET_MIN_W(win)` | die kleinste Breite (`GUI_WINDOW_SET_MIN_SIZE`), 0 = keine |
| `GUI_WINDOW_GET_MIN_H(win)` | die kleinste Höhe |
| `GUI_WINDOW_GET_MAX_W(win)` | die größte Breite (`GUI_WINDOW_SET_MAX_SIZE`), 0 = keine |
| `GUI_WINDOW_GET_MAX_H(win)` | die größte Höhe |
| `GUI_WINDOW_GET_DEFAULT(win)` | der Standard-Knopf (`GUI_WINDOW_DEFAULT`), -1 = keiner |
| `GUI_WINDOW_GET_CANCEL(win)` | der Abbrechen-Knopf (`GUI_WINDOW_CANCEL`), -1 = keiner |
| `GUI_DOCK_GET(win, key$)` | Kopf, Rand, Abstand oder Fuge des Docks (`GUI_DOCK_SET`), logisch |
| `GUI_WINDOW_GLOW_GET(win, key$)` | ein Wert des Glanzes (`GUI_WINDOW_GLOW_SET`): Dauer und Pause in ms, Art und Richtung als Zahl |
| `GUI_GET_CONTRAST$()` | der Modus aus `GUI_SET_CONTRAST`: `"system"`, `"high"` oder `"normal"` |
| `GUI_GET_CURSORS()` | setzt die gui die Mauszeiger selbst (`GUI_CURSORS`)? |
| `GUI_GET_MNEMONICS()` | zeigt die gui die Alt-Buchstaben immer (`GUI_MNEMONICS`)? |

## Dock: andockbare Leisten

Ein **Dock** ordnet ein Fenster wie eine Entwicklungsumgebung: Leisten links,
rechts und unten, mehrere in einer Gruppe als Reiter, ziehbare Trennlinien
zwischen den Bereichen und zwischen den Gruppen. Die Mitte bleibt dem
Programm (dort steht etwa der Editor). Wer einen Reiter zieht, legt die
Leiste woandershin: auf den Kopf einer anderen Gruppe (dann als Reiter), in
eine Gruppe hinein (dann teilt sie die Gruppe), an den Rand der Mitte (dann
bekommt sie den Bereich dort) oder irgendwohin sonst (dann **schwebt** sie
obenauf; ein Doppelklick auf ihren Kopf dockt sie wieder an). Ein Hinweis
zeigt beim Ziehen, wo sie landet.

```basic
IMPORT "gui"
SCREEN(1000, 700, "Dock", 1)
DIM w AS GUI_WINDOW : w = GUI_WINDOW("Dock", 0, 0, 1000, 700)
GUI_WINDOW_CHROME(w, FALSE)
GUI_DOCK(w, 0, 0, 1000, 700)
GUI_DOCK_PANEL(w, "dateien", "Dateien", "links")
GUI_DOCK_PANEL(w, "ausgabe", "Ausgabe", "unten")
GUI_DOCK_TAB(w, "log", "Log", "ausgabe")
DIM baum AS GUI_WIDGET : baum = GUI_LISTBOX(w, 0, 0, 10, 10, ["a.dh", "b.dh"])
DIM liste AS GUI_WIDGET : liste = GUI_LISTBOX(w, 0, 0, 10, 10, [])
DIM log AS GUI_WIDGET : log = GUI_LISTBOX(w, 0, 0, 10, 10, [])
DIM editor AS GUI_WIDGET : editor = GUI_TEXTAREA(w, 0, 0, 10, 10)
GUI_DOCK_ADD(w, "dateien", baum)
GUI_DOCK_ADD(w, "ausgabe", liste)
GUI_DOCK_ADD(w, "log", log)

SUB verteilen()
    DIM x AS INTEGER
    DIM y AS INTEGER
    DIM b AS INTEGER
    DIM h AS INTEGER
    (x, y, b, h) = GUI_DOCK_RECT(w, "dateien") : IF b > 0 THEN GUI_SET_BOUNDS(baum, x, y, b, h)
    (x, y, b, h) = GUI_DOCK_RECT(w, "ausgabe") : IF b > 0 THEN GUI_SET_BOUNDS(liste, x, y, b, h)
    (x, y, b, h) = GUI_DOCK_RECT(w, "log") : IF b > 0 THEN GUI_SET_BOUNDS(log, x, y, b, h)
    (x, y, b, h) = GUI_DOCK_CENTER(w) : GUI_SET_BOUNDS(editor, x, y, b, h)
END SUB
verteilen()
WHILE NOT QUITREQUESTED()
    GUI_UPDATE()
    IF GUI_DOCK_CHANGED(w) THEN verteilen()
    CLS(0)
    GUI_DRAW()
    FLIP()
WEND
```

**Wer verteilt was?** Das Dock weiß, *wo* eine Leiste steht, das Programm
weiß, *was* in ihr steht. Das Dock blendet die Widgets einer Leiste ein und
aus (hinterer Reiter, Bereich aus, ausgeblendet) und zeichnet sie obenauf,
wenn ihre Leiste schwebt -- ein Klick dort geht an die Leiste, nicht an den
Editor darunter. Verteilen tut sie das Programm selbst, in `GUI_DOCK_RECT`,
sobald `GUI_DOCK_CHANGED` es sagt. Ein Dock, das die Widgets selbst
anordnet, hätte jede gewachsene Leiste umgebaut. Was neben die Reiter in den
Kopf gehört (Filterfeld, Zähler, ein Knopf), kommt in `GUI_DOCK_HEAD_RECT`.

**Ein ganzes Fenster als Leiste** (`GUI_DOCK_WINDOW`): das Dock setzt es
randlos auf die Leiste, schaltet es mit ihr ein und aus und hält es in der
Reihenfolge der Fenster direkt über dem Gastfenster -- auch nachdem jemand
ins Gastfenster geklickt hat. So kommt eine `.dhform` als Leiste herein,
etwa die eines Plugins der IDE: ihre Widgets verweisen über Nummern
aufeinander, und in ein fremdes Fenster eingesetzt verrutschten die.

**Abreißen** (echte Fenster, siehe [Als echtes OS-Fenster](#als-echtes-os-fenster)):
eine schwebende Leiste, an ihrem Kopf über den Rand des Hauptfensters
gezogen, wird ein **eigenes Fenster des Systems** -- neben das Programm oder
auf den zweiten Schirm. Es hat keinen Rahmen des Systems; ihr Kopf bleibt der
Griff (bei `GUI_DOCK_WINDOW` die Titelleiste der gui, bei `GUI_DOCK_ADD` der
Kopf mit den Reitern), unten rechts der Griff für die Größe. Den Kopf über
einen Bereich des Docks gezogen, zeigt der Hinweis das Ziel, und beim
Loslassen dockt sie dort an; ein Doppelklick auf den Kopf holt sie in ihren
Bereich. Ihr Kreuz (und Alt+F4) schließt sie wie das Kreuz am Reiter.
`GUI_DOCK_MOVE(w, name$, "fenster")` reißt vom Programm aus ab,
`GUI_DOCK_WHERE$` sagt dann `window`, und `GUI_DOCK_STATE$` merkt sich die
Lage auf dem Bildschirm. Wo es keine echten Fenster gibt, bleibt die Leiste
schwebend im Gastfenster.

Eine Leiste aus `GUI_DOCK_ADD` behält dabei ihre Widgets im Gastfenster --
die Handles bleiben gültig, und `GUI_DOCK_RECT` liefert weiter das Rechteck,
in das das Programm sie verteilt (es liegt dort, wo die Leiste schwebte).
Gezeichnet und bedient wird dieser Ausschnitt in ihrem eigenen Fenster; im
Hauptfenster ist die Stelle frei. Eine Gruppe aus Leisten beider Arten reißt
nicht ab.

**Die Anordnung merken:** `GUI_DOCK_STATE$` liefert sie als JSON (Größen in
logischen Punkten, also unabhängig von `GUI_SCALE`), `GUI_DOCK_SET_STATE`
übernimmt sie. Leisten, die der Stand nennt, die es aber noch nicht gibt,
merkt sich das Dock -- wird eine solche Leiste später angemeldet, kommt sie
an ihren alten Platz. Eine schwebende Leiste, die außerhalb liegt (etwa weil
das Fenster kleiner ist als beim Sichern), wird ins Dock geholt.

Vorgaben: Kopf 22, Rand 8, Abstand 8, Fuge 2 (`GUI_DOCK_SET`). Ein Bereich
und eine Gruppe werden nicht schmaler als 60 Punkte. Eine schwebende Leiste
liegt auch über angedockten *Fenstern* (Leisten aus `GUI_DOCK_WINDOW`): die
stehen in der Reihenfolge der Fenster direkt über dem Gastfenster, darum
zeichnet das Dock seine schwebenden Leisten erst nach ihnen, und Klicks,
`GUI_HIT_TEST` und `GUI_WINDOW_AT` gehen dort an die Leiste.
