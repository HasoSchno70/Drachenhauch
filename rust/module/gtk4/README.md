# gtk4 -- GTK 4 for Drachenhauch / GTK 4 für Drachenhauch

A module of its own (native library), not part of the runtime: windows,
widgets, menus, dialogs and Builder UIs with GTK 4. GTK is loaded when the
program calls `GTK4_INIT` -- the module itself is built without GTK. Where
GTK 3 and GTK 4 behave alike, the commands are those of the module `gtk`
with the prefix `GTK4_`.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Fenster, Widgets,
Menüs, Dialoge und Oberflächen mit GTK 4. GTK wird erst geladen, wenn das
Programm `GTK4_INIT` ruft -- das Modul selbst baut ohne GTK. Wo sich GTK 3
und GTK 4 gleich verhalten, heißen die Befehle wie im Modul `gtk`, nur mit
`GTK4_` davor.

```basic
IMPORT "gtk4"
IF NOT GTK4_INIT() THEN END
DIM f AS GTK4WIDGET = GTK4_WINDOW("Hallo", 320, 120)
DIM k AS GTK4WIDGET = GTK4_BUTTON("_Klick")
GTK4_ADD(f, k)
GTK4_CONNECT(k, "clicked", "knopf")
GTK4_SHOW(f)
FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
    PRINT tag; " "; signal
    RETURN FALSE
END FUNCTION
GTK4_MAIN(beiSignal)         ' closing the last window ends it
```

**GTK itself / GTK selbst:** Linux: the package `libgtk-4-1` (Ubuntu 24.04:
4.14; the dialogs need 4.10, Debian 12 and Ubuntu 22.04 are older).
macOS: `brew install gtk4` (not tried yet / noch nicht ausprobiert).
Windows: the `bin` folder of a GTK 4 build -- the ready-made ZIP of
[gvsbuild](https://github.com/wingtk/gvsbuild) -- next to the module in
`gtk4/bin/` (in a package also next to `paket.json`, which names the folder
as a supplement that `dhrt --export` takes along), or named by `GTK4_INIT(path)` or `DHRT_GTK4_PATH`. Without
GTK, `GTK4_INIT` says so in one sentence; without a display it returns
FALSE. Functions from GTK 4.10 on are optional: an older GTK runs
everything but the dialogs, which name the version they need.

## What is different from `gtk` / Was anders ist als in `gtk`

| | `gtk` (GTK 3) | `gtk4` |
|---|---|---|
| Menu bar / Menüleiste | `GTK_MENUBAR()` | `GTK4_MENUBAR(window)` -- belongs to the window (its actions and shortcuts) / gehört zum Fenster |
| Menu item / Menüpunkt | a widget | its action: `GTK4_BUTTON_CLICK` triggers it, `GTK4_SET_PROPERTY(item, "enabled", FALSE)` greys it out / seine Aktion |
| `"-"` in a menu | separator item / Trennpunkt | starts a new section (GTK draws a line), returns it / ein neuer Abschnitt |
| Message / Meldung | `GTK_MESSAGE$(parent, text, kind)` waits | `GTK4_MESSAGE(parent, text, tag, buttons)` does not wait; `GTK4_MESSAGE$` waits / wartet nicht, `$` wartet |
| File chooser / Dateiwahl | waits | `GTK4_FILE_OPEN`/`_SAVE` with a tag, or `$` forms that wait |
| Window border / Fensterrand | border-width 10 | the child added to a window gets a 10 px margin / das Kind bekommt 10 Punkte Rand |
| Images / Bilder | `GtkImage` | `GtkPicture` (natural size / natürliche Größe) |
| Builder UI | Glade (GTK 3) | Cambalache (GTK 4); `<signal>` works without a scope (the module connects them) |

GTK 3 signal names that no longer exist are mapped / Signalnamen aus GTK 3,
die es nicht mehr gibt, werden umgesetzt: `delete-event` on a window →
`close-request`, `changed` on a drop-down → `notify::selected`, `changed`
on a text area → its buffer. The program sees the name it asked for.

## Two loops / Zwei Schleifen

- `GTK4_MAIN(handler)` runs a `GMainLoop`; every signal calls
  `handler(tag, signal)` while it runs. A handler returning TRUE tells GTK
  "handled" (`close-request`: keep the window open). / Jedes Signal ruft den
  Handler, solange die Schleife läuft.
- `GTK4_ITERATE()` processes what is pending and returns; signals become
  events: `MODULE_EVENT_NEXT("gtk4")`, `MODULE_EVENT_KIND$()` = signal,
  `MODULE_EVENT_DATA$()` = tag. Use it next to `SCREEN` or the gui. / Für die
  eigene Schleife, auch neben `SCREEN`; Signale werden Ereignisse.
  With `WINDOW_WAIT_EVENTS` a thread of the module waits for what GLib waits
  for (input, timers) and wakes `FLIP` (dhrt 2026.57 or later). / Neben
  `WINDOW_WAIT_EVENTS` weckt ein Faden des Moduls `FLIP`, sobald GTK etwas
  zu tun hat.

A signal raised inside a handler is queued and handled right after it.
**Next to raylib** GDK 4 leaves its own OpenGL context current (on Windows
even when it draws with Cairo) -- raylib's window would turn black. The
module restores the program's context after each GTK command and before
each handler (`DHRT_GTK4_GL_LASSEN=1` turns this off). Measured on Windows;
on Linux the same guard runs with GLX/EGL, not measured yet. / Neben raylib
stellt das Modul dessen OpenGL-Kontext nach jedem GTK-Befehl wieder her.

## Dialogs without waiting / Dialoge ohne Warten

```basic
GTK4_MESSAGE(fenster, "Weiter?", "frage", "Ja|Nein")    ' returns at once
' later the signal "response" with the tag "frage":
' GTK4_RESULT$("frage") = "Ja", "Nein" or "" (cancelled)
GTK4_DIALOG_CANCEL("frage")                              ' closes it, answer ""
DIM a AS STRING = GTK4_MESSAGE$(fenster, "OK?", "OK", 5000)   ' waits, at most 5 s
```

Escape counts as the last button. A dialog opened with a tag that is still
open cancels the older one. / ESC gilt als der letzte Knopf.

## A function instead of a tag / Eine Funktion statt des Kennworts

`GTK4_CONNECT` and `GTK4_TIMEOUT` also take a function. It is called with the
widget (`GTK4_TIMEOUT`: without arguments) whenever the signal comes -- in
either loop and in every command in which GTK raises a signal
(`GTK4_BUTTON_CLICK`, `GTK4_SET_TEXT` → `changed`), right away, also nested.
TRUE from it is the answer to GTK (`delete-event`: keep the window open);
an error in it is an error of the command in which the signal came. The
module lets the function go when GTK drops the connection (widget
destroyed, timer done). Needs dhrt with interface 3 of the modules. /
`GTK4_CONNECT` und `GTK4_TIMEOUT` nehmen auch eine Funktion. Sie wird mit dem
Widget gerufen, sobald das Signal kommt -- in beiden Schleifen und in
jedem Befehl, in dem GTK ein Signal auslöst, sofort, auch verschachtelt.
TRUE aus ihr ist die Antwort an GTK; ein Fehler in ihr ist ein Fehler des
Befehls, in dem das Signal kam.

```basic
FUNCTION geklickt(w AS GTK4WIDGET) AS BOOLEAN
    PRINT GTK4_GET_TEXT$(w)
    RETURN FALSE
END FUNCTION
GTK4_CONNECT(k, "clicked", geklickt)
```

A widget has one handle: `GTK4_BUILDER_GET` twice returns the same, and the
function gets the program's handle (`w = k`). / Ein Widget hat ein Handle:
zweimal `GTK4_BUILDER_GET` liefert dasselbe.

## Commands / Befehle

| Command / Befehl | What it does / Was es tut |
|---|---|
| `GTK4_INIT(path = "") AS BOOLEAN` | loads GTK 4; FALSE without a display / lädt GTK 4; FALSE ohne Bildschirm |
| `GTK4_VERSION$()` | e.g. `4.14.5` |
| `GTK4_MAIN(handler)` | GTK's loop with callbacks / Schleife mit Rückrufen |
| `GTK4_QUIT()` | ends `GTK4_MAIN` / beendet sie |
| `GTK4_ITERATE() AS INTEGER` | process pending work, signals become events / Anstehendes abarbeiten |
| `GTK4_WINDOW_COUNT()` | open windows (dialogs do not count) / offene Fenster |
| `GTK4_TIMEOUT(ms, tag)` | signal `timeout` once after `ms`, or calls the function `tag()` / einmal nach `ms`, oder ruft die Funktion |
| `GTK4_CONNECT(widget, signal, tag)` | a tag or a function `tag(widget)` / Kennwort oder Funktion: `clicked`, `changed`, `toggled`, `value-changed`, `activate`, `close-request`, `notify::label` ... |
| `GTK4_SHOW(widget)` | present a window, show a hidden widget / Fenster zeigen |
| `GTK4_FREE(widget)` | close the window or take the widget out of its container, free the handle / schließen oder herausnehmen |
| `GTK4_GET_TYPE$(widget)` | `GtkButton`, `GMenu`, `GSimpleAction` ... |
| `GTK4_GET_WIDTH(widget)`, `GTK4_GET_HEIGHT(widget)` | size GTK allocated / Größe |
| `GTK4_RENDERER$(window)` | `GskGLRenderer`, `GskCairoRenderer` ... |
| `GTK4_WINDOW(title, width = 400, height = 300)` | a window / ein Fenster |
| `GTK4_BOX(vertical = TRUE, spacing = 6)` | a box / eine Kiste |
| `GTK4_GRID(spacing = 6)` | a grid / ein Raster |
| `GTK4_NOTEBOOK()`, `GTK4_NOTEBOOK_ADD(notebook, child, label) AS INTEGER` | tabs / Reiterwerk |
| `GTK4_NOTEBOOK_COUNT(notebook)`, `GTK4_NOTEBOOK_INDEX(notebook, child)`, `GTK4_NOTEBOOK_GET_PAGE(notebook, page)` | how many pages, where a child is now (-1 = not here), the child of a page / Seiten zählen und finden |
| `GTK4_NOTEBOOK_REMOVE(notebook, page)`, `GTK4_NOTEBOOK_MOVE(notebook, page, to)` | remove a page (its child stays a handle), move it (`-1` = to the end) / entfernen, umstellen |
| `GTK4_NOTEBOOK_SET_LABEL(notebook, page, label)`, `GTK4_NOTEBOOK_GET_LABEL$(notebook, page)` | the label of a tab / Reiter umbenennen |
| `GTK4_NOTEBOOK_SET_CLOSABLE(notebook, page, tag)`, `GTK4_NOTEBOOK_CLOSE_SEND(notebook, page)`, `GTK4_NOTEBOOK_GET_CLOSING()` | a close button in the tab: reports `close` or calls `tag(child)`, the program removes the page; `""` = no button / Knopf zum Schließen |
| `GTK4_NOTEBOOK_SET_REORDERABLE(notebook, on)`, `GTK4_NOTEBOOK_GET_REORDERABLE(notebook, page)` | tabs movable with the mouse (later ones too), signal `page-reordered` / umordnen |
| `GTK4_WINDOW_SET_PARENT(window, parent = NIL, modal = FALSE)`, `GTK4_WINDOW_GET_PARENT(window)` | keep the window above another (closes with it), modal blocks it / über einem anderen |
| `GTK4_WINDOW_SET_SIZE(window, width, height)`, `GTK4_WINDOW_GET_WIDTH(window)`, `GTK4_WINDOW_GET_HEIGHT(window)` | the default size, which GTK 4 follows when the user resizes -- to remember until the next start; GTK 4 has no window position / Größe zum Merken, eine Lage kennt GTK 4 nicht |
| `GTK4_WINDOW_SET_MAXIMIZED(window, on)`, `GTK4_WINDOW_GET_MAXIMIZED(window)`, `GTK4_WINDOW_SET_FULLSCREEN(window, on)` | maximize (the window manager does it, not at once), full screen / maximieren, Vollbild |
| `GTK4_WINDOW_SET_ICON(window, icon)`, `GTK4_WINDOW_GET_ICON$(window)` | an image file (its folder joins the icon search path) or an icon name, `""` = none / Symbol |
| `GTK4_HEADERBAR(window, title = "", subtitle = "")`, `GTK4_HEADERBAR_ADD(headerbar, child, end = FALSE)` | header bar in place of the title bar; `GTK4_SET_TEXT` sets the title / Kopfleiste |
| `GTK4_PANED(vertical = FALSE)` | two panes with a divider: the first `GTK4_ADD` left (top), the second right / Teiler |
| `GTK4_REVEALER()` | shows and hides its child (property `reveal-child`) / Aufdecker |
| `GTK4_LISTBOX()`, `GTK4_LISTBOX_CLEAR(listbox)` | a list: rows with `GTK4_ADD`, selection with `GTK4_GET_SELECTED` / Liste |
| `GTK4_SCROLLED()` | scrolled area / Rollbereich |
| `GTK4_FRAME(label = "")` | frame / Rahmen |
| `GTK4_ADD(parent, child, expand = FALSE)` | into a box, window, frame or scrolled area / hinein |
| `GTK4_ATTACH(grid, child, column, row, width = 1, height = 1)` | into the grid / ins Raster |
| `GTK4_BUTTON(label, icon = "")`, `GTK4_BUTTON_CLICK(button)` | button (`_` = Alt key), with an icon from the theme (without a label just the icon); click also toggles a check box or triggers a menu item / Knopf |
| `GTK4_TOGGLE_BUTTON(label, icon = "", checked = FALSE)` | toggle button (`GTK4_SET_CHECKED`, `toggled`) / Umschaltknopf |
| `GTK4_ICON(name, size = 16)`, `GTK4_ICON_PATH_ADD(path)` | an icon from the theme; a folder of your own icons / Sinnbild |
| `GTK4_MENU_BUTTON(icon = "open-menu-symbolic")` | a button that pops up its menu, `GTK4_MENU(button, "")` / Menüknopf |
| `GTK4_LABEL(text)` | label / Beschriftung |
| `GTK4_ENTRY(text = "")` | text entry / Eingabefeld |
| `GTK4_CHECKBOX(label, checked = FALSE)` | check box / Kästchen |
| `GTK4_RADIO(label, group = NIL, checked = FALSE)` | radio button; without `group` the first of a new group, otherwise it joins the group of that button; `GTK4_GET_SELECTED`/`GTK4_SET_SELECTED` on any button mean the group / Radioknopf |
| `GTK4_SWITCH(on = FALSE)` | on/off switch (`GTK4_SET_CHECKED`, signal `notify::active`) / Schalter |
| `GTK4_EXPANDER(label, expanded = FALSE)` | a heading that folds its child open; open = `GTK4_SET_CHECKED`, heading = `GTK4_SET_TEXT` / Aufklapper |
| `GTK4_DROPDOWN(items)`, `GTK4_DROPDOWN_ADD(dropdown, text)`, `GTK4_DROPDOWN_CLEAR(dropdown)` | drop-down / Klappliste |
| `GTK4_TEXTAREA()` | multi-line text / Textbereich |
| `GTK4_SLIDER(min, max, step = 1, vertical = FALSE)` | slider / Regler |
| `GTK4_SPINBUTTON(min, max, step = 1)` | spin button / Drehfeld |
| `GTK4_PROGRESS()` | progress bar (value 0..1) / Fortschritt |
| `GTK4_PROGRESS_PULSE(progress, step = 0.1)` | one pulse when nobody knows how long it takes; `GTK4_GET_VALUE` is -1 until `GTK4_SET_VALUE` / unbestimmter Fortschritt |
| `GTK4_SPINNER(on = FALSE)` | busy spinner, `GTK4_SET_CHECKED` starts and stops it / Ladekringel |
| `GTK4_STACK()`, `GTK4_STACK_ADD(stack, child, name, title = "") AS INTEGER` | one page visible at a time; switch with `GTK4_SET_TEXT` (name) or `GTK4_SET_SELECTED` (position) / Stapel |
| `GTK4_STACK_SWITCHER(stack)` | a row of buttons for the pages of a stack / Umschalter |
| `GTK4_IMAGE(path, width = -1, height = -1)` | image from a file or from an IMAGE of the program; -1 = by the aspect ratio; a photo comes turned as the camera noted / Bild |
| `GTK4_IMAGE_SET(image, path, width = -1, height = -1)` | shows another picture (file or IMAGE) / Bild tauschen |
| `GTK4_IMAGE_GET_WIDTH(image)`, `GTK4_IMAGE_GET_HEIGHT(image)` | the size shown (for `GTK4_ICON` its pixel size) |
| `GTK4_SNAPSHOT(widget, path)` | what a widget currently shows, as a PNG; lays the window out and draws afresh, so a change made just before is in it / was ein Widget gerade zeigt, als PNG |
| `GTK4_CANVAS() AS GTK4WIDGET` | an area the program draws itself, in a function on `draw`; reports mouse, wheel and keys / eine Fläche, die das Programm selbst zeichnet; in GTK 4 eine Zeichenfunktion je Fläche, eine zweite ersetzt die erste |
| `GTK4_REDRAW(widget)` | draw it again soon / bald neu zeichnen |
| `GTK4_CANVAS_SAVE(canvas, path, width, height, scale = 1)` | lets the `draw` function draw into a file: `.png`, `.pdf` or `.svg` / zeichnet in eine Datei |
| `GTK4_SET_CURSOR(widget, name)`, `GTK4_GET_CURSOR$(widget)` | mouse pointer: `"pointer"`, `"grab"`, `"crosshair"` ..., `""` = the usual one / der Mauszeiger darüber |
| `GTK4_DRAW_SCALE(scale, x = 0, y = 0)` | only in `draw`, like all of these: from here the origin is at `x`, `y` and everything `scale` times as large / ab hier verschoben und vergrößert |
| `GTK4_DRAW_ROTATE(degrees, x = 0, y = 0)` | from here everything is turned `degrees` clockwise around `x`, `y` -- text along a circle; `-degrees` turns back / ab hier um `x`, `y` gedreht, im Uhrzeigersinn |
| `GTK4_DRAW_LINE(x1, y1, x2, y2, color, width = 1, dash = 0)` | line, dashed with `dash` / Linie, mit `dash` gestrichelt |
| `GTK4_DRAW_CURVE(x1, y1, x2, y2, x3, y3, x4, y4, color, width = 1, dash = 0)` | Bezier curve from 1 to 4 / Bezierkurve |
| `GTK4_DRAW_RECT(x, y, width, height, color, radius = 0, line = 0)` | filled; `line` > 0 = only the outline, that wide / gefüllt, mit `line` nur der Rand |
| `GTK4_DRAW_CIRCLE(x, y, r, color, line = 0)`, `GTK4_DRAW_POLYGON(points, color, line = 0)` | circle, polygon from `[x, y, x, y ...]` / Kreis, Vieleck |
| `GTK4_DRAW_TEXT(text, x, y, color, font = "", width = 0, align = "left", lines = 1)` | `x`, `y` = top left, font such as `"Sans Bold 12px"`; with `width` aligned in it, ending in an ellipsis after `lines` lines; without, `x` is the edge or centre / Text |
| `GTK4_DRAW_IMAGE(path, x, y, width, height, radius = 0, opacity = 1)` | a picture file fills the rectangle, centred, what sticks out is cut off; `radius` = half the width makes a circle; loaded as fine as the zoom needs (three times that for PDF/SVG), turned as the camera noted / ein Bild füllt das Rechteck, rund mit `radius` |
| `GTK4_DRAW_TEXT_WIDTH(text, font = "") AS FLOAT` | also outside `draw` / wie breit er wird, auch außerhalb |
| `GTK4_EVENT_GET_X()`, `GTK4_EVENT_GET_Y()` | where in the widget, in a function on `button-press-event`, `button-release-event`, `motion-notify-event`, `scroll-event`, `key-press-event` ... (in GTK 4 hängt das Modul sie an Controller) / wo im Widget, in einer Funktion an einem Ereignis |
| `GTK4_EVENT_GET_BUTTON()`, `GTK4_EVENT_GET_CLICKS()` | 1 left, 2 middle, 3 right (moving: the one held); 2 = double click / Knopf und Klicks |
| `GTK4_EVENT_GET_SCROLL()` | wheel: 1 = one step down, -1 up, touchpads also fractions / Mausrad |
| `GTK4_EVENT_GET_KEY$()`, `GTK4_EVENT_HAS(key)` | the key (`"Delete"`, `"Left"`, `"a"`); whether `"ctrl"`, `"shift"`, `"alt"` is held / die Taste; was gehalten wird |
| `GTK4_EVENT_SEND(widget, signal, x = 0, y = 0, button = 1, clicks = 1, keys = "") AS BOOLEAN` | the same event as if from mouse or keyboard, for tests; `scroll-event`: button 1 = down, -1 = up / dasselbe, als käme es von Maus oder Tastatur |
| `GTK4_SEPARATOR(vertical = FALSE)` | separator / Trennlinie |
| `GTK4_TABLE(columns, multiple = FALSE) AS GTK4WIDGET` | a table with column headers, also a tree (GtkTreeView, in GTK 4 deprecated since 4.10 but still there); put it into `GTK4_SCROLLED`. Rows carry a fixed number, never their position. Clicking a header sorts naturally (2 before 10, ignoring case). Signals `changed` (selection), `row-activated` (double click, Enter) / Tabelle oder Baum mit Spalten |
| `GTK4_TABLE_ADD(table, cells, parent = -1, id = -1) AS INTEGER` | appends a row below `parent` (-1 = top level); returns its number: `id`, or with -1 the next free one. Numbers become text / hängt eine Zeile an |
| `GTK4_TABLE_SET(table, row, column, text)`, `GTK4_TABLE_GET$(table, row, column)` | a cell / eine Zelle |
| `GTK4_TABLE_REMOVE(table, row)`, `GTK4_TABLE_CLEAR(table)` | removes a row with everything below it / empties the table (numbers count from 1 again) |
| `GTK4_TABLE_ROWS(table, parent = -1) AS ARRAY OF INTEGER` | the numbers of the rows below `parent`, in the order shown / die Nummern in der Reihenfolge der Anzeige |
| `GTK4_TABLE_PARENT(table, row) AS INTEGER` | the row above, -1 = top level / die Zeile darüber |
| `GTK4_TABLE_EXPAND(table, row = -1, on = TRUE)`, `GTK4_TABLE_IS_EXPANDED(table, row)` | expand or collapse a row, -1 = all / auf- und zuklappen |
| `GTK4_TABLE_SELECT(table, row, on = TRUE)`, `GTK4_TABLE_SELECTION(table) AS ARRAY OF INTEGER` | add a row to the selection or remove it (with `multiple`); all selected rows. `GTK4_SET_SELECTED`/`GTK4_GET_SELECTED` take the row number, -1 = none / Auswahl |
| `GTK4_TABLE_SORT(table, column, descending = FALSE)` | sorts like a click on the header; -1 = no longer (the order stays) / sortieren |
| `GTK4_TABLE_EDITABLE(table, column, tag)` | makes a column editable: after an edit the text is in the cell, then signal `edited`, or calls `tag(table)`; `""` = no longer / Spalte bearbeitbar |
| `GTK4_TABLE_EDITED_ROW()`, `GTK4_TABLE_EDITED_COLUMN()` | where the last edit was / wo zuletzt bearbeitet wurde |
| `GTK4_TABLE_EDIT_SEND(table, row, column, text)` | edits a cell as typing would, for tests / bearbeitet wie eine Eingabe |
| `GTK4_CALENDAR(date = "")` | calendar, without `date` on today; `GTK4_GET_TEXT$`/`GTK4_SET_TEXT` read and set the day as `"YYYY-MM-DD"`; signals `day-selected` (on every day set, as in GTK 3), `month-changed` (the module reports it once per change of month or year); GTK 4 reports no double click / Kalender, der Tag als `"JJJJ-MM-TT"` |
| `GTK4_CALENDAR_MARK(calendar, day, on = TRUE)`, `GTK4_CALENDAR_IS_MARKED(calendar, day)` | highlight a day of the month shown (`day` 0 = all); marks stay when the month changes -- set them again on `month-changed` / Tag hervorheben, die Marken bleiben beim Blättern stehen |
| `GTK4_INPUT$(parent, text, value = "", title = "")` | asks for a line of text, `value` given in advance; "" = cancelled. The buttons speak the language of GTK / fragt nach einer Zeile Text |
| `GTK4_DIALOG(parent, title, buttons, width = -1, height = -1) AS GTK4WIDGET` | a dialog of your own (GtkDialog, deprecated since GTK 4.10 but still there), modal above `parent`; `GTK4_ADD` puts widgets into it, an entry presses the last button with Enter / ein eigener Dialog |
| `GTK4_DIALOG_RUN(dialog) AS INTEGER` | shows it and waits (signals keep coming): the index of the button from 0, -1 = closed or Escape; then hidden, can be shown again until `GTK4_FREE` / zeigt und wartet |
| `GTK4_DIALOG_RESPOND(dialog, index)` | ends it as if button `index` had been pressed (-1 = closed), e.g. from a callback / beendet ihn |
| `GTK4_DIALOG_RUNNING() AS GTK4WIDGET` | the innermost running dialog (also `GTK4_INPUT$`), otherwise NIL / der laufende Dialog |
| `GTK4_DROPDOWN_ENTRY(items, text = "")` | a drop-down one can also type into (GtkComboBoxText, deprecated since GTK 4.10 but still there; `changed` also while typing); `GTK4_GET_TEXT$`/`GTK4_SET_TEXT` = the text, `GTK4_GET_SELECTED` = -1 if it is none of the items / Klappliste, in die man auch schreiben kann |
| `GTK4_ENTRY_COMPLETION(entry, items, anywhere = FALSE)` | suggestions while typing in an entry or `GTK4_DROPDOWN_ENTRY`, ignoring case; `anywhere` = also inside an item (`"burg"` finds `"Hamburg"`); empty `items` removes them / Vorschläge beim Tippen, mit `anywhere` auch mitten im Eintrag |
| `GTK4_ENTRY_SUGGESTIONS(entry) AS ARRAY OF STRING` | what is suggested for the current text, in the order of `items` / was gerade vorgeschlagen wird |
| `GTK4_COLOR_BUTTON(color = "#000000") AS GTK4WIDGET` | a button showing a colour; `GTK4_GET_TEXT$`/`GTK4_SET_TEXT` = `"#rrggbb"` (with opacity `"#rrggbbaa"`; anything CSS understands goes in), signal `color-set` / Farbknopf |
| `GTK4_FONT_BUTTON(font = "Sans 12") AS GTK4WIDGET` | a button for a font like `"Sans Bold 12"`; `GTK4_GET_TEXT$`/`GTK4_SET_TEXT`, signal `font-set` / Schriftknopf |
| `GTK4_COLOR_CHOOSE$(parent, color = "", title = "")`, `GTK4_FONT_CHOOSE$(parent, font = "", title = "")` | the colour or font dialog of GTK (deprecated since 4.10 but still there), value given in advance; "" = cancelled. Runs like `GTK4_DIALOG_RUN` (0 = cancel, 1 = OK); the font stays as given while GTK 4 is still loading its list / Farb- oder Schriftwahl als Dialog |
| `GTK4_MENU_RADIO(menu, label, group = NIL, tag = "", checked = FALSE) AS GTK4WIDGET` | a menu item of a radio group (without `group` a new one); the tag comes only for the newly chosen item; `GTK4_GET_SELECTED`/`GTK4_SET_SELECTED` on any item mean the group / Radio-Menüpunkt |
| `GTK4_CONTEXT_MENU(widget) AS GTK4WIDGET` | the widget's context menu (right button, Menu key, Shift+F10) for `GTK4_MENU_ITEM`; replaces a built-in one; in a table the click first selects the row under it. In GTK 4 any widget in the window takes clicks (a label or a box too); a child with its own context menu comes first / Kontextmenü |
| `GTK4_POPOVER(widget) AS GTK4WIDGET` | a popover at `widget`, a container for `GTK4_ADD`; `GTK4_SHOW` opens it / Sprechblase |
| `GTK4_SHORTCUT(keys, tag)` | a shortcut in every window without a menu item (`"<Control>k"`, `"F5"`): signal `shortcut`, or calls `tag(window)`; the same keys again replace it, `""` removes it / Kürzel ohne Menüpunkt |
| `GTK4_SHORTCUT_SEND(window, keys) AS BOOLEAN` | presses a shortcut the way GTK asks on a key press, for tests (menu shortcuts too); TRUE = it took effect / drückt ein Kürzel |
| `GTK4_TEXT_GET_CURSOR(widget)`, `GTK4_TEXT_SET_CURSOR(widget, pos)` | cursor in characters from 0 like `MID$`, -1 = end; setting scrolls it into view / Schreibmarke |
| `GTK4_TEXT_GET_SELECTION_START`, `GTK4_TEXT_GET_SELECTION_END` `(widget)`, `GTK4_TEXT_SELECT(widget, start, end)` | the selection / Auswahl |
| `GTK4_TEXT_INSERT(widget, text)` | at the cursor, replacing the selection; one undo step / an der Schreibmarke einfügen |
| `GTK4_TEXT_REPLACE(widget, start, end, text)` | one undo step / ersetzen |
| `GTK4_TEXT_SCROLL_TO(widget, pos, align = -1)` | into view; `align` 0..1 = at that height / in Sicht rollen |
| `GTK4_TEXT_TAG_SET(widget, name, property, value)` | create a tag or set its property (`weight`, `style`, `scale`, `foreground`, `family` ...) / Auszeichnung anlegen |
| `GTK4_TEXT_TAG_APPLY(widget, name, start, end)`, `GTK4_TEXT_TAG_REMOVE(widget, name = "", start = 0, end = -1)`, `GTK4_TEXT_HAS_TAG(widget, name, pos)` | apply, remove (`""` = all), ask / auszeichnen, abnehmen, fragen |
| `GTK4_TEXT_UNDO`, `GTK4_TEXT_REDO` `(widget) AS BOOLEAN` | undo and redo (the buffer's own in GTK 4; typed letters merge into words, the space belongs to the next one); FALSE when there is nothing / Rückgängig, Wiederholen |
| `GTK4_TEXT_CAN_UNDO`, `GTK4_TEXT_CAN_REDO`, `GTK4_TEXT_UNDO_CLEAR` `(widget)` | ask, forget the history / fragen, vergessen |
| `GTK4_TEXT_POS_AT(widget, x = -1, y = -1)` | the character at a point, without `x`, `y` under the mouse event being handled (`button-press-event`); -1 = none there / das Zeichen an einem Punkt, sonst unter dem laufenden Mausereignis |
| `GTK4_TEXT_GET_MENU(widget)` | the extra menu GTK 4 appends to the text area's own right-click menu, for `GTK4_MENU_ITEM`; valid at any time (GTK 4 has no `populate-popup`) / das Zusatzmenü am Rechtsklick-Menü |
| `GTK4_TEXT_IMAGE_SET(widget, pos, path, width, height)` | draws a picture, centred, above the line containing `pos`; the text, its positions and the undo history stay as they are. One per line, gone once its tags are removed (`GTK4_TEXT_TAG_REMOVE`) / Bild über einer Zeile, der Text bleibt, wie er ist |
| `GTK4_TEXT_IMAGE_CLEAR(widget)`, `GTK4_TEXT_IMAGE_AT(widget, x = -1, y = -1)` | remove all pictures; the start of the line whose picture is at a point (without `x`, `y` under the mouse event being handled), -1 = none there / alle wegnehmen, das Bild an einem Punkt |
| `GTK4_SCROLL_TO(widget)` | scrolls the widget into view, in every scrolled area around it (from GTK 4.12 through the viewport, which would otherwise scroll back to a button just clicked) / rollt das Widget in Sicht |
| `GTK4_DRAG_SOURCE(widget, text)` | can be dragged with the mouse, carrying `text`; a picture of it follows the pointer; `""` = no longer. A GtkDragSource in the capture phase, so a click stays a click; `drag-end` can be connected once it is set / lässt sich mit der Maus ziehen und nimmt `text` mit |
| `GTK4_DROP_TARGET(widget, tag)` | takes what is dragged in this program: signal `drop`, or calls the function `tag(widget)`, once the drag is over (so the widgets may be freed); `""` = no longer. At its edge the scrolled area around it scrolls along / hier lässt sich ablegen: Signal `drop` oder die Funktion, wenn das Ziehen vorbei ist (die Widgets dürfen dann weg); am Rand rollt der Rollbereich mit |
| `GTK4_DRAG_GET_TEXT$()`, `GTK4_DRAG_GET_X()`, `GTK4_DRAG_GET_Y()` | what is (or was last) dragged, and where in the target the pointer is -- in `drop` and in `GTK4_CONNECT(target, "drag-motion", ...)`; `drag-motion` of the new target comes before `drag-leave` of the old; both can be connected once `GTK4_DROP_TARGET` or `GTK4_DROP_FILES` is set / was gezogen wird oder wurde, und wo im Ziel der Zeiger steht |
| `GTK4_DROP_FILES(widget, tag)` | takes files from the file manager -- always copied, never moved: signal `drop-files`, or calls the function `tag(widget)`; `""` = no longer. Works next to `GTK4_DROP_TARGET` on the same widget / nimmt Dateien aus dem Dateimanager an, immer kopiert, nie verschoben |
| `GTK4_DRAG_GET_FILES() AS ARRAY OF STRING` | the files dropped last, full paths (what is no file, such as a web address, is left out) / die zuletzt abgelegten Dateien |
| `GTK4_DROP_ACCEPTS(widget, kind) AS BOOLEAN` | does the widget take `"text"` (from `GTK4_DRAG_SOURCE`) or `"files"` here, i.e. is the drop target for it on the widget? / nimmt das Widget hier Text oder Dateien an? |
| `GTK4_DROP_FILES_SEND(widget, files, x = 0, y = 0)` | drops files as if from the file manager, through the same `file://` list, for tests / legt Dateien ab wie der Dateimanager |
| `GTK4_DROP_SEND(widget, text, x = 0, y = 0)` | drops `text` as if the mouse had done it (like `GTK4_BUTTON_CLICK`) / legt ab, als hätte es die Maus getan |
| `GTK4_MENUBAR(window)` | menu bar of the window, a widget to place / Menüleiste |
| `GTK4_MENU(parent, label) AS GTK4WIDGET` | a menu in a bar or menu / ein Menü |
| `GTK4_MENU_ITEM(menu, label, tag = "", shortcut = "", position = -1)` | item with signal `activate`, `"<Control>s"`; label `"-"` = new section; position in the section / Menüpunkt |
| `GTK4_MENU_CHECK(menu, label, tag = "", shortcut = "", checked = FALSE)` | item with a check mark: every change raises `activate`, `GTK4_GET_CHECKED` reads it / mit Häkchen |
| `GTK4_SET_TEXT(widget, text)`, `GTK4_GET_TEXT$(widget)` | entry, label, button, check box, window title, frame, menu item, text area, progress text, calendar day (drop-down: read only); an entry reports one `changed` as in GTK 3, none for the same text |
| `GTK4_SET_VALUE(widget, value)`, `GTK4_GET_VALUE(widget)` | slider, spin button, progress; a number typed into a spin button counts even before Enter or a focus change / eine getippte Zahl gilt auch ohne Eingabetaste |
| `GTK4_SET_CHECKED(widget, checked)`, `GTK4_GET_CHECKED(widget)` | check box, toggle button, menu item with check mark, radio button, switch, expander, spinner |
| `GTK4_SET_SELECTED(widget, index)`, `GTK4_GET_SELECTED(widget)` | drop-down item, notebook page, list row, radio group, stack page (from 0, -1 = none) |
| `GTK4_SET_PROPERTY(widget, name, value)` | any GObject property; enums by name (`"center"`), flags as `"a\|b"`, a widget handle for a widget property (`"label-widget"`), a colour as in CSS (`"#b3541e"`) / jede Eigenschaft |
| `GTK4_GET_PROPERTY$`, `GTK4_GET_PROPERTY_INT`, `GTK4_GET_PROPERTY_FLOAT`, `GTK4_GET_PROPERTY_BOOL` `(widget, name)` | read a property / lesen |
| `GTK4_CSS(css, name = "")` | CSS for all windows; with a name it replaces the previous one of that name / für alle Fenster |
| `GTK4_SET_SETTING(name, value)`, `GTK4_GET_SETTING$(name)` | a GTK setting (`gtk-application-prefer-dark-theme` ...) / Einstellung |
| `GTK4_ADD_CLASS(widget, class)`, `GTK4_REMOVE_CLASS(widget, class)` | CSS classes |
| `GTK4_BUILDER(source) AS GTK4BUILDER` | a Cambalache UI from a file or text; `<signal handler="x">` becomes tag `x` / Oberfläche laden |
| `GTK4_BUILDER_GET(builder, id) AS GTK4WIDGET` | a widget by id |
| `GTK4_BUILDER_FREE(builder)` | free the UI (its widgets stay) / freigeben |
| `GTK4_MESSAGE(parent, text, tag, buttons = "OK")` | message with buttons `"Ja\|Nein"`, answer as `response` / Meldung ohne Warten |
| `GTK4_MESSAGE$(parent, text, buttons = "OK", timeout_ms = 0)` | the same, waiting; returns the button, "" = cancelled or timed out |
| `GTK4_FILE_OPEN(parent, tag, title = "", filter = "", folder = "")`, `GTK4_FILE_OPEN$(parent, title = "", filter = "", timeout_ms = 0, folder = "")` | the file chooser; filter `"Text\|*.txt;*.md"`; opens in `folder` if it exists, otherwise the system decides (behind `timeout_ms`, which came first here -- `folder:` by name works in both modules) |
| `GTK4_FILE_SAVE(parent, tag, title = "", name = "", filter = "", folder = "")`, `GTK4_FILE_SAVE$(parent, title = "", name = "", filter = "", timeout_ms = 0, folder = "")` | the same for saving |
| `GTK4_FILES_OPEN(parent, title = "", filter = "", folder = "", timeout_ms = 0) AS ARRAY OF STRING` | several files at once, waiting; an empty array = cancelled / mehrere Dateien auf einmal |
| `GTK4_FOLDER_OPEN$(parent, title = "", folder = "", timeout_ms = 0)` | chooses a folder, waiting; "" = cancelled / einen Ordner wählen |
| `GTK4_RESULT$(tag)` | the answer of the dialog / die Antwort |
| `GTK4_DIALOG_CANCEL(tag = "") AS INTEGER` | cancel it ("" = all), returns how many; a file dialog that goes through the desktop portal (Linux) is cancelled once the portal has answered, usually within milliseconds -- GTK crashed when it was cancelled earlier / abbrechen; eine Dateiwahl ueber das Portal erst, wenn es geantwortet hat |

Errors name the command (`GTK4_SET_PROPERTY: GtkEntry hat keine
Eigenschaft 'x'`); a freed handle says so like every built-in one. A widget
of a closed window can still be asked. / Ein Widget eines geschlossenen
Fensters lässt sich weiter fragen.

Examples / Beispiele: `examples/225_gtk4_modul.dh` (both loops, menu,
dialogs, next to a raylib window), `examples/226_gtk4_notizen.dh` (menu,
text area, file chooser, question on quit, Builder dialog, CSS). Design and
measurements / Entwurf und Messungen: `docs/intern/entwurf-modul-gtk4.md`.
Tests: `tests/pruef/werkzeugkette/modul_gtk4.dhtest`.
