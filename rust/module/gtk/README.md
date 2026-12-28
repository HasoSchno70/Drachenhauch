# gtk -- GTK 3 for Drachenhauch / GTK 3 für Drachenhauch

A module of its own (native library), not part of the runtime: windows,
widgets, menus, dialogs and Glade UIs with GTK 3. GTK is loaded when the
program calls `GTK_INIT` -- the module itself is built without GTK.
Ein eigenes Modul (Bibliothek), nicht Teil der Laufzeit: Fenster, Widgets,
Menüs, Dialoge und Glade-Oberflächen mit GTK 3. GTK wird erst geladen, wenn
das Programm `GTK_INIT` ruft -- das Modul selbst baut ohne GTK.

```basic
IMPORT "gtk"
IF NOT GTK_INIT() THEN END
DIM f AS GTKWIDGET = GTK_WINDOW("Hallo", 320, 120)
DIM k AS GTKWIDGET = GTK_BUTTON("_Klick")
GTK_ADD(f, k)
GTK_CONNECT(k, "clicked", "knopf")
GTK_SHOW(f)
FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
    PRINT tag; " "; signal
    RETURN FALSE
END FUNCTION
GTK_MAIN(beiSignal)          ' closing the last window ends it
```

**GTK itself / GTK selbst:** Linux: the package `libgtk-3-0` (installed on
almost every desktop / auf fast jedem Desktop da). macOS: `brew install
gtk+3`. Windows: a folder with `libgtk-3-0.dll` and its DLLs -- next to the
module in `gtk3/bin/` (in a package also next to `paket.json`, which names
the folder as a supplement that `dhrt --export` takes along), or named by `GTK_INIT(path)` or `DHRT_GTK_PATH`
(MSYS2: `mingw-w64-ucrt-x86_64-gtk3`). Without GTK, `GTK_INIT` says so in
one sentence; without a display it returns FALSE.

## Two loops / Zwei Schleifen

- `GTK_MAIN(handler)` runs GTK's loop; every signal calls
  `handler(tag, signal)` while it runs. A handler returning TRUE tells GTK
  "handled" (`delete-event`: keep the window open). / Die Schleife von GTK;
  jedes Signal ruft den Handler, solange sie läuft.
- `GTK_ITERATE()` processes what is pending and returns; signals become
  events: `MODULE_EVENT_NEXT("gtk")`, `MODULE_EVENT_KIND$()` = signal,
  `MODULE_EVENT_DATA$()` = tag. Use it next to `SCREEN` or the gui. / Für die
  eigene Schleife, auch neben `SCREEN`; Signale werden Ereignisse.
  With `WINDOW_WAIT_EVENTS` a thread of the module waits for what GLib waits
  for (input, timers) and wakes `FLIP` (dhrt 2026.57 or later). / Neben
  `WINDOW_WAIT_EVENTS` weckt ein Faden des Moduls `FLIP`, sobald GTK etwas
  zu tun hat.

A signal raised by the program itself while no `GTK_MAIN` runs
(`GTK_BUTTON_CLICK`, `GTK_SET_TEXT` → `changed`) is always an event. A signal
raised inside a handler is queued and handled right after it (its answer to
GTK is FALSE). / Ein Signal im Handler kommt gleich danach.

## A function instead of a tag / Eine Funktion statt des Kennworts

`GTK_CONNECT` and `GTK_TIMEOUT` also take a function. It is called with the
widget (`GTK_TIMEOUT`: without arguments) whenever the signal comes -- in
either loop and in every command in which GTK raises a signal
(`GTK_BUTTON_CLICK`, `GTK_SET_TEXT` → `changed`), right away, also nested.
TRUE from it is the answer to GTK (`delete-event`: keep the window open);
an error in it is an error of the command in which the signal came. The
module lets the function go when GTK drops the connection (widget
destroyed, timer done). Needs dhrt with interface 3 of the modules. /
`GTK_CONNECT` und `GTK_TIMEOUT` nehmen auch eine Funktion. Sie wird mit dem
Widget gerufen, sobald das Signal kommt -- in beiden Schleifen und in
jedem Befehl, in dem GTK ein Signal auslöst, sofort, auch verschachtelt.
TRUE aus ihr ist die Antwort an GTK; ein Fehler in ihr ist ein Fehler des
Befehls, in dem das Signal kam.

```basic
FUNCTION geklickt(w AS GTKWIDGET) AS BOOLEAN
    PRINT GTK_GET_TEXT$(w)
    RETURN FALSE
END FUNCTION
GTK_CONNECT(k, "clicked", geklickt)
```

A widget has one handle: `GTK_BUILDER_GET` twice returns the same, and the
function gets the program's handle (`w = k`). / Ein Widget hat ein Handle:
zweimal `GTK_BUILDER_GET` liefert dasselbe.

## Commands / Befehle

| Command / Befehl | What it does / Was es tut |
|---|---|
| `GTK_INIT(path = "") AS BOOLEAN` | loads GTK 3; FALSE without a display / lädt GTK 3; FALSE ohne Bildschirm |
| `GTK_VERSION$()` | e.g. `3.24.41` |
| `GTK_MAIN(handler)` | GTK's loop with callbacks / Schleife mit Rückrufen |
| `GTK_QUIT()` | ends `GTK_MAIN` / beendet sie |
| `GTK_ITERATE() AS INTEGER` | process pending work, signals become events / Anstehendes abarbeiten |
| `GTK_WINDOW_COUNT()` | open windows (dialogs do not count) / offene Fenster |
| `GTK_TIMEOUT(ms, tag)` | signal `timeout` once after `ms`, or calls the function `tag()` / einmal nach `ms`, oder ruft die Funktion |
| `GTK_CONNECT(widget, signal, tag)` | a tag or a function `tag(widget)` / Kennwort oder Funktion: `clicked`, `changed`, `toggled`, `value-changed`, `activate`, `delete-event`, `notify::label` ... |
| `GTK_SHOW(widget)` | show with children / samt Kindern zeigen |
| `GTK_FREE(widget)` | destroy and free the handle / zerstören und freigeben |
| `GTK_GET_TYPE$(widget)` | `GtkButton` ... |
| `GTK_GET_WIDTH(widget)`, `GTK_GET_HEIGHT(widget)` | size GTK allocated / Größe |
| `GTK_WINDOW(title, width = 400, height = 300)` | a window, 10 px border / ein Fenster |
| `GTK_BOX(vertical = TRUE, spacing = 6)` | a box / eine Kiste |
| `GTK_GRID(spacing = 6)` | a grid / ein Raster |
| `GTK_NOTEBOOK()`, `GTK_NOTEBOOK_ADD(notebook, child, label) AS INTEGER` | tabs / Reiterwerk |
| `GTK_NOTEBOOK_REMOVE(notebook, page)`, `GTK_NOTEBOOK_COUNT(notebook)` | removes a page (the child stays a valid handle) / how many pages / Seite weg, Anzahl |
| `GTK_NOTEBOOK_INDEX(notebook, child)`, `GTK_NOTEBOOK_GET_PAGE(notebook, page)` | where a child is now (-1 = not here) / the child of a page -- pages move, children stay / wo ein Kind steht, das Kind einer Seite |
| `GTK_NOTEBOOK_SET_LABEL(notebook, page, label)`, `GTK_NOTEBOOK_GET_LABEL$(notebook, page)` | the tab's label, also with a close button / Reiter umbenennen |
| `GTK_NOTEBOOK_SET_CLOSABLE(notebook, page, tag)` | a close button in the tab: reports `close` or calls `tag(child)`; it does not close by itself -- the program removes the page (after asking about unsaved work); `""` = no button / schließbar |
| `GTK_NOTEBOOK_GET_CLOSING() AS GTKWIDGET` | the child whose close button was pressed last (for a tag), otherwise NIL |
| `GTK_NOTEBOOK_CLOSE_SEND(notebook, page)` | presses the close button, for tests |
| `GTK_NOTEBOOK_SET_REORDERABLE(notebook, on)`, `GTK_NOTEBOOK_GET_REORDERABLE(notebook, page)` | tabs can be dragged (all pages, later ones too); signal `page-reordered` / umordnen |
| `GTK_NOTEBOOK_MOVE(notebook, page, to)` | moves a page (-1 = to the end) / verschieben |
| `GTK_SCROLLED()` | scrolled area / Rollbereich |
| `GTK_SCROLL_TO(widget)` | scrolls the widget into view / rollt das Widget in Sicht |
| `GTK_FRAME(label = "")` | frame / Rahmen |
| `GTK_ADD(parent, child, expand = FALSE)` | into a box or container / hinein |
| `GTK_ATTACH(grid, child, column, row, width = 1, height = 1)` | into the grid / ins Raster |
| `GTK_BUTTON(label, icon = "")`, `GTK_BUTTON_CLICK(button)` | button (`_` = Alt key), optionally with a theme icon (`"edit-find-symbolic"`), label "" = icon only, or empty to take a child with `GTK_ADD` / Knopf, wahlweise mit Sinnbild; leer nimmt er mit `GTK_ADD` ein Kind auf |
| `GTK_TOGGLE_BUTTON(label, icon = "", checked = FALSE)` | toggle button (`toggled`) / Umschaltknopf |
| `GTK_ICON(name, size = 16)` | an icon from the theme / Sinnbild aus dem Thema |
| `GTK_ICON_PATH_ADD(path)` | a folder of your own icons (laid out like `hicolor`) / Ordner mit eigenen Sinnbildern |
| `GTK_HEADERBAR(window, title = "", subtitle = "")` | header bar in place of the title bar; `GTK_SET_TEXT` = title / Kopfleiste statt Titelleiste |
| `GTK_HEADERBAR_ADD(headerbar, child, end = FALSE)` | left, or right with `end` / links oder rechts hinein |
| `GTK_MENU_BUTTON(icon = "open-menu-symbolic")` | a button that pops up `GTK_MENU(button, "")` / Menüknopf |
| `GTK_LISTBOX()`, `GTK_LISTBOX_CLEAR(listbox)` | a list of any widgets (`row-selected`, `row-activated`) / Liste |
| `GTK_PANED(vertical = FALSE)` | two panes with a movable divider (`position`) / zwei Flächen mit Teiler |
| `GTK_REVEALER()` | shows and hides its child with a transition (`reveal-child`) / blendet ein und aus |
| `GTK_EXPANDER(label, expanded = FALSE)` | a heading that folds its child open; open = `GTK_SET_CHECKED`, heading = `GTK_SET_TEXT`, signal `notify::expanded` / Aufklapper |
| `GTK_STACK()`, `GTK_STACK_ADD(stack, child, name, title = "") AS INTEGER` | one page visible at a time; switch with `GTK_SET_TEXT` (name) or `GTK_SET_SELECTED` (position) / Stapel |
| `GTK_STACK_SWITCHER(stack)` | a row of buttons for the pages of a stack (shows `title`) / Umschalter |
| `GTK_LABEL(text)` | label / Beschriftung |
| `GTK_ENTRY(text = "")` | text entry / Eingabefeld |
| `GTK_CHECKBOX(label, checked = FALSE)` | check box / Kästchen |
| `GTK_RADIO(label, group = NIL, checked = FALSE)` | radio button; `group` = a button already in the group, without it a new group starts; GTK selects the first of a group, `checked` selects this one. `toggled` comes for the old and the new one / Radioknopf; `group` = ein Knopf der Gruppe, ohne ihn beginnt eine neue; `toggled` kommt beim alten und beim neuen, siehe [unten](#radio-buttons--radioknöpfe) |
| `GTK_TABLE(columns, multiple = FALSE) AS GTKWIDGET` | a table with column headers, also a tree (GtkTreeView); put it into `GTK_SCROLLED`. Rows carry a fixed number, never their position. Clicking a header sorts naturally (2 before 10, ignoring case). Signals `changed` (selection), `row-activated` (double click, Enter) / Tabelle oder Baum mit Spalten |
| `GTK_TABLE_ADD(table, cells, parent = -1, id = -1) AS INTEGER` | appends a row below `parent` (-1 = top level); returns its number: `id`, or with -1 the next free one. Numbers become text / hängt eine Zeile an |
| `GTK_TABLE_SET(table, row, column, text)`, `GTK_TABLE_GET$(table, row, column)` | a cell / eine Zelle |
| `GTK_TABLE_REMOVE(table, row)`, `GTK_TABLE_CLEAR(table)` | removes a row with everything below it / empties the table (numbers count from 1 again) |
| `GTK_TABLE_ROWS(table, parent = -1) AS ARRAY OF INTEGER` | the numbers of the rows below `parent`, in the order shown / die Nummern in der Reihenfolge der Anzeige |
| `GTK_TABLE_PARENT(table, row) AS INTEGER` | the row above, -1 = top level / die Zeile darüber |
| `GTK_TABLE_EXPAND(table, row = -1, on = TRUE)`, `GTK_TABLE_IS_EXPANDED(table, row)` | expand or collapse a row, -1 = all / auf- und zuklappen |
| `GTK_TABLE_SELECT(table, row, on = TRUE)`, `GTK_TABLE_SELECTION(table) AS ARRAY OF INTEGER` | add a row to the selection or remove it (with `multiple`); all selected rows. `GTK_SET_SELECTED`/`GTK_GET_SELECTED` take the row number, -1 = none / Auswahl |
| `GTK_TABLE_SORT(table, column, descending = FALSE)` | sorts like a click on the header; -1 = no longer (the order stays) / sortieren |
| `GTK_TABLE_EDITABLE(table, column, tag)` | makes a column editable: after an edit the text is in the cell, then signal `edited`, or calls `tag(table)`; `""` = no longer / Spalte bearbeitbar |
| `GTK_TABLE_EDITED_ROW()`, `GTK_TABLE_EDITED_COLUMN()` | where the last edit was / wo zuletzt bearbeitet wurde |
| `GTK_TABLE_EDIT_SEND(table, row, column, text)` | edits a cell as typing would, for tests / bearbeitet wie eine Eingabe |
| `GTK_COLOR_BUTTON(color = "#000000") AS GTKWIDGET` | a button showing a colour; `GTK_GET_TEXT$`/`GTK_SET_TEXT` = `"#rrggbb"` (with opacity `"#rrggbbaa"`; anything CSS understands goes in), signal `color-set` / Farbknopf |
| `GTK_FONT_BUTTON(font = "Sans 12") AS GTKWIDGET` | a button for a font like `"Sans Bold 12"`; `GTK_GET_TEXT$`/`GTK_SET_TEXT`, signal `font-set` / Schriftknopf |
| `GTK_CALENDAR(date = "")` | calendar, without `date` on today; `GTK_GET_TEXT$`/`GTK_SET_TEXT` read and set the day as `"YYYY-MM-DD"` (while GTK turns the month without a day only `"YYYY-MM"`); signals `day-selected`, `day-selected-double-click`, `month-changed` / Kalender, der Tag als `"JJJJ-MM-TT"` |
| `GTK_CALENDAR_MARK(calendar, day, on = TRUE)`, `GTK_CALENDAR_IS_MARKED(calendar, day)` | highlight a day of the month shown (`day` 0 = all); marks stay when the month changes -- set them again on `month-changed` / Tag hervorheben, die Marken bleiben beim Blättern stehen |
| `GTK_DROPDOWN(items)`, `GTK_DROPDOWN_ADD(dropdown, text)`, `GTK_DROPDOWN_CLEAR(dropdown)` | drop-down / Klappliste |
| `GTK_DROPDOWN_ENTRY(items, text = "")` | a drop-down one can also type into (`changed` also while typing); `GTK_GET_TEXT$`/`GTK_SET_TEXT` = the text, `GTK_GET_SELECTED` = -1 if it is none of the items / Klappliste, in die man auch schreiben kann |
| `GTK_ENTRY_COMPLETION(entry, items, anywhere = FALSE)` | suggestions while typing in an entry or `GTK_DROPDOWN_ENTRY`, ignoring case; `anywhere` = also inside an item (`"burg"` finds `"Hamburg"`); empty `items` removes them / Vorschläge beim Tippen, mit `anywhere` auch mitten im Eintrag |
| `GTK_ENTRY_SUGGESTIONS(entry) AS ARRAY OF STRING` | what is suggested for the current text, in the order of `items` / was gerade vorgeschlagen wird |
| `GTK_TEXTAREA()` | multi-line text; takes its buffer's signals too (`changed`, `notify::cursor-position`) / Textbereich |
| `GTK_TEXT_GET_CURSOR(widget)`, `GTK_TEXT_SET_CURSOR(widget, pos)` | cursor in characters from 0 like `MID$`, -1 = end; setting scrolls it into view / Schreibmarke |
| `GTK_TEXT_GET_SELECTION_START`, `GTK_TEXT_GET_SELECTION_END` `(widget)`, `GTK_TEXT_SELECT(widget, start, end)` | the selection / Auswahl |
| `GTK_TEXT_INSERT(widget, text)` | at the cursor, replacing the selection; one undo step / an der Schreibmarke einfügen |
| `GTK_TEXT_MOVE_SELECTION(widget, pos)` | moves the selection to `pos`, as if dragged with the mouse; the cursor ends up behind it; one undo step / verschiebt die Auswahl an `pos`, wie mit der Maus gezogen |
| `GTK_TEXT_REPLACE(widget, start, end, text)` | one undo step / ersetzen |
| `GTK_TEXT_SCROLL_TO(widget, pos, align = -1)` | into view; `align` 0..1 = at that height / in Sicht rollen |
| `GTK_TEXT_POS_AT(widget, x = -1, y = -1)` | the character at a point, without `x`, `y` under the mouse event being handled (`button-press-event`); -1 = none there / das Zeichen an einem Punkt, sonst unter dem laufenden Mausereignis |
| `GTK_TEXT_GET_MENU(widget)` | the right-click menu, only while a function connected to `populate-popup` runs / das Rechtsklick-Menü, nur in einer Funktion an `populate-popup` |
| `GTK_TEXT_TAG_SET(widget, name, property, value)` | create a tag or set its property (`weight`, `style`, `scale`, `foreground`, `family` ...) / Auszeichnung anlegen |
| `GTK_TEXT_TAG_APPLY(widget, name, start, end)`, `GTK_TEXT_TAG_REMOVE(widget, name = "", start = 0, end = -1)`, `GTK_TEXT_HAS_TAG(widget, name, pos)` | apply, remove (`""` = all), ask / auszeichnen, abnehmen, fragen |
| `GTK_TEXT_IMAGE_SET(widget, pos, path, width, height)` | draws a picture, centred, above the line containing `pos`; the text, its positions and the undo history stay as they are. One per line, gone once its tags are removed (`GTK_TEXT_TAG_REMOVE`) / Bild über einer Zeile, der Text bleibt, wie er ist |
| `GTK_TEXT_IMAGE_CLEAR(widget)`, `GTK_TEXT_IMAGE_AT(widget, x = -1, y = -1)` | remove all pictures; the start of the line whose picture is at a point (without `x`, `y` under the mouse event being handled), -1 = none there / alle wegnehmen, das Bild an einem Punkt |
| `GTK_SNAPSHOT(widget, path)` | what a widget currently shows, as a PNG, drawn as in the window (column headers of a table included); a CSS transition of the theme appears as far as it has run, so a test switches them off with `GTK_CSS("* { transition: none; }")` / was ein Widget gerade zeigt, als PNG, gezeichnet wie im Fenster (samt Spaltenköpfen einer Tabelle); ein CSS-Übergang des Themas erscheint so weit, wie er gelaufen ist -- ein Test schaltet sie mit `GTK_CSS("* { transition: none; }")` ab |
| `GTK_CANVAS() AS GTKWIDGET` | an area the program draws itself, in a function on `draw`; reports mouse, wheel and keys / eine Fläche, die das Programm selbst zeichnet; siehe [unten](#drawing--zeichnen) |
| `GTK_REDRAW(widget)` | draw it again soon / bald neu zeichnen |
| `GTK_CANVAS_SAVE(canvas, path, width, height, scale = 1)` | lets the `draw` function draw into a file: `.png`, `.pdf` or `.svg` / zeichnet in eine Datei |
| `GTK_SET_CURSOR(widget, name)` | mouse pointer: `"pointer"`, `"grab"`, `"crosshair"` ..., `""` = the usual one / der Mauszeiger darüber |
| `GTK_DRAW_SCALE(scale, x = 0, y = 0)` | only in `draw`, like all of these: from here the origin is at `x`, `y` and everything `scale` times as large / ab hier verschoben und vergrößert |
| `GTK_DRAW_ROTATE(degrees, x = 0, y = 0)` | from here everything is turned `degrees` clockwise around `x`, `y` -- text along a circle; `-degrees` turns back / ab hier um `x`, `y` gedreht, im Uhrzeigersinn |
| `GTK_DRAW_LINE(x1, y1, x2, y2, color, width = 1, dash = 0)` | line, dashed with `dash` / Linie, mit `dash` gestrichelt |
| `GTK_DRAW_CURVE(x1, y1, x2, y2, x3, y3, x4, y4, color, width = 1, dash = 0)` | Bezier curve from 1 to 4 / Bezierkurve |
| `GTK_DRAW_RECT(x, y, width, height, color, radius = 0, line = 0)` | filled; `line` > 0 = only the outline, that wide / gefüllt, mit `line` nur der Rand |
| `GTK_DRAW_CIRCLE(x, y, r, color, line = 0)`, `GTK_DRAW_POLYGON(points, color, line = 0)` | circle, polygon from `[x, y, x, y ...]` / Kreis, Vieleck |
| `GTK_DRAW_TEXT(text, x, y, color, font = "", width = 0, align = "left", lines = 1)` | `x`, `y` = top left, font such as `"Sans Bold 12px"`; with `width` aligned in it, ending in an ellipsis after `lines` lines; without, `x` is the edge or centre / Text |
| `GTK_DRAW_IMAGE(path, x, y, width, height, radius = 0, opacity = 1)` | a picture file fills the rectangle, centred, what sticks out is cut off; `radius` = half the width makes a circle; loaded as fine as the zoom needs (three times that for PDF/SVG), turned as the camera noted / ein Bild füllt das Rechteck, rund mit `radius` |
| `GTK_DRAW_TEXT_WIDTH(text, font = "") AS FLOAT` | also outside `draw` / wie breit er wird, auch außerhalb |
| `GTK_EVENT_GET_X()`, `GTK_EVENT_GET_Y()` | where in the widget, in a function on `button-press-event`, `button-release-event`, `motion-notify-event`, `scroll-event`, `key-press-event` ... / wo im Widget, in einer Funktion an einem Ereignis |
| `GTK_EVENT_GET_BUTTON()`, `GTK_EVENT_GET_CLICKS()` | 1 left, 2 middle, 3 right (moving: the one held); 2 = double click / Knopf und Klicks |
| `GTK_EVENT_GET_SCROLL()` | wheel: 1 = one step down, -1 up, touchpads also fractions / Mausrad |
| `GTK_EVENT_GET_KEY$()`, `GTK_EVENT_HAS(key)` | the key (`"Delete"`, `"Left"`, `"a"`); whether `"ctrl"`, `"shift"`, `"alt"` is held / die Taste; was gehalten wird |
| `GTK_EVENT_SEND(widget, signal, x = 0, y = 0, button = 1, clicks = 1, keys = "") AS BOOLEAN` | the same event as if from mouse or keyboard, for tests; keys reach GTK's own bindings too (Enter in an entry, arrows); `scroll-event`: button 1 = down, -1 = up / dasselbe, als käme es von Maus oder Tastatur, Tasten auch an GTKs eigene Belegungen |
| `GTK_TEXT_UNDO`, `GTK_TEXT_REDO` `(widget) AS BOOLEAN` | undo and redo; FALSE when there is nothing / Rückgängig, Wiederholen |
| `GTK_TEXT_CAN_UNDO`, `GTK_TEXT_CAN_REDO`, `GTK_TEXT_UNDO_CLEAR` `(widget)` | ask, forget the history / fragen, vergessen |
| `GTK_SLIDER(min, max, step = 1, vertical = FALSE)` | slider / Regler |
| `GTK_SPINBUTTON(min, max, step = 1)` | spin button / Drehfeld |
| `GTK_TOOLBAR()`, `GTK_TOOLBAR_ADD(toolbar, label, icon = "", tag = "", position = -1) AS GTKWIDGET` | toolbar; a button with an icon from the theme (tooltip = label), `tag` a tag or a function for `clicked`, `"-"` = separator; other widgets with `GTK_ADD` (expand stretches them) / Werkzeugleiste |
| `GTK_TOOLBAR_COUNT(toolbar)`, `GTK_TOOLBAR_INDEX(toolbar, item)` | how many items / where an item is (-1 = not here) |
| `GTK_STATUSBAR()` | status bar: `GTK_SET_TEXT` replaces all messages, `GTK_GET_TEXT$` gives the one shown / Statusleiste |
| `GTK_STATUSBAR_PUSH(statusbar, text)`, `GTK_STATUSBAR_POP(statusbar)` | a temporary message over the shown one, and away again |
| `GTK_PROGRESS()` | progress bar (value 0..1) / Fortschritt |
| `GTK_PROGRESS_PULSE(progress, step = 0.1)` | one pulse when nobody knows how long it takes; `GTK_GET_VALUE` is -1 until `GTK_SET_VALUE` / unbestimmter Fortschritt |
| `GTK_SWITCH(on = FALSE)` | on/off switch (`GTK_SET_CHECKED`, signal `notify::active`) / Schalter |
| `GTK_SPINNER(on = FALSE)` | busy spinner, `GTK_SET_CHECKED` starts and stops it / Ladekringel |
| `GTK_IMAGE(path, width = -1, height = -1)` | image from a file or from an IMAGE of the program; -1 = by the aspect ratio; a photo comes turned as the camera noted / Bild |
| `GTK_IMAGE_SET(image, path, width = -1, height = -1)` | shows another picture (file or IMAGE) / Bild tauschen |
| `GTK_IMAGE_GET_WIDTH(image)`, `GTK_IMAGE_GET_HEIGHT(image)` | the size shown (for `GTK_ICON` its pixel size) |
| `GTK_SEPARATOR(vertical = FALSE)` | separator / Trennlinie |
| `GTK_DRAG_SOURCE(widget, text)` | can be dragged with the mouse, carrying `text`; a picture of it follows the pointer; `""` = no longer / lässt sich mit der Maus ziehen und nimmt `text` mit |
| `GTK_DROP_TARGET(widget, tag)` | takes what is dragged in this program: signal `drop`, or calls the function `tag(widget)`, once the drag is over (so the widgets may be freed); `""` = no longer. At its edge the scrolled area around it scrolls along / hier lässt sich ablegen: Signal `drop` oder die Funktion, wenn das Ziehen vorbei ist (die Widgets dürfen dann weg); am Rand rollt der Rollbereich mit |
| `GTK_DRAG_GET_TEXT$()`, `GTK_DRAG_GET_X()`, `GTK_DRAG_GET_Y()` | what is (or was last) dragged, and where in the target the pointer is -- in `drop` and in `GTK_CONNECT(target, "drag-motion", ...)`; `drag-motion` of the new target comes before `drag-leave` of the old / was gezogen wird oder wurde, und wo im Ziel der Zeiger steht |
| `GTK_DROP_FILES(widget, tag)` | takes files from the file manager -- always copied, never moved: signal `drop-files`, or calls the function `tag(widget)`; `""` = no longer. Works next to `GTK_DROP_TARGET` on the same widget; a text area or entry keeps taking dragged text / nimmt Dateien aus dem Dateimanager an, immer kopiert, nie verschoben; ein Textbereich nimmt weiter gezogenen Text |
| `GTK_DRAG_GET_FILES() AS ARRAY OF STRING` | the files dropped last, full paths (what is no file, such as a web address, is left out) / die zuletzt abgelegten Dateien |
| `GTK_DROP_ACCEPTS(widget, kind) AS BOOLEAN` | does GTK take `"text"` (from `GTK_DRAG_SOURCE`), `"files"` or `"plain"` (plain text from any program, as a text area does) here? / nimmt GTK hier Text, Dateien oder einfachen Text an? |
| `GTK_DROP_FILES_SEND(widget, files, x = 0, y = 0)` | drops files as if from the file manager, through the same `file://` list, for tests / legt Dateien ab wie der Dateimanager |
| `GTK_DROP_SEND(widget, text, x = 0, y = 0)` | drops `text` as if the mouse had done it (like `GTK_BUTTON_CLICK`) / legt ab, als hätte es die Maus getan |
| `GTK_MENUBAR()` | menu bar / Menüleiste |
| `GTK_MENU(parent, label) AS GTKWIDGET` | a menu in a bar or menu, returns the menu / ein Menü |
| `GTK_MENU_ITEM(menu, label, tag = "", shortcut = "", position = -1)` | item, `"<Control>s"`; label `"-"` = separator; `position` = its place from 0; the shortcut works while the item is sensitive, also behind a menu button and in full screen / Menüpunkt, das Kürzel gilt, solange er bedienbar ist |
| `GTK_MENU_RADIO(menu, label, group = NIL, tag = "", checked = FALSE) AS GTKWIDGET` | a menu item of a radio group (without `group` a new one); the tag comes only for the newly chosen item; `GTK_GET_SELECTED`/`GTK_SET_SELECTED` on any item mean the group / Radio-Menüpunkt |
| `GTK_CONTEXT_MENU(widget) AS GTKWIDGET` | the widget's context menu (right button, Menu key, Shift+F10) for `GTK_MENU_ITEM`; replaces a built-in one; in a table or list the click first selects the row under it. Needs a widget that takes clicks (not a label, image or box) / Kontextmenü |
| `GTK_POPOVER(widget) AS GTKWIDGET` | a popover at `widget`, a container for `GTK_ADD`; `GTK_SHOW` opens it / Sprechblase |
| `GTK_SHORTCUT(keys, tag)` | a shortcut in every window without a menu item (`"<Control>k"`, `"F5"`): signal `shortcut`, or calls `tag(window)`; the same keys again replace it, `""` removes it / Kürzel ohne Menüpunkt |
| `GTK_SHORTCUT_SEND(window, keys) AS BOOLEAN` | presses a shortcut the way GTK asks on a key press, for tests (menu shortcuts too); TRUE = it took effect / drückt ein Kürzel |
| `GTK_MENU_CHECK(menu, label, tag = "", shortcut = "", checked = FALSE)` | item with a check mark; every change raises `activate`, read it with `GTK_GET_CHECKED` / mit Häkchen |
| `GTK_SET_TEXT(widget, text)`, `GTK_GET_TEXT$(widget)` | entry, label, button, check box, window title, frame, menu item, text area, progress text, calendar day, drop-down with entry (plain drop-down: read only) |
| `GTK_SET_VALUE(widget, value)`, `GTK_GET_VALUE(widget)` | slider, spin button, progress; a number typed into a spin button counts even before Enter or a focus change / eine getippte Zahl gilt auch ohne Eingabetaste |
| `GTK_SET_CHECKED(widget, checked)`, `GTK_GET_CHECKED(widget)` | check box, toggle button, radio button, check menu item (FALSE on the selected radio button changes nothing) |
| `GTK_SET_SELECTED(widget, index)`, `GTK_GET_SELECTED(widget)` | drop-down item, notebook page, list row, the button of a radio group -- any of its buttons asks for the whole group, counted in the order they were made (from 0, -1 = none; a radio group always has one) |
| `GTK_SET_PROPERTY(widget, name, value)` | any GObject property; enums by name (`"center"`), flags as `"a\|b"`, a widget handle for a widget property (`"image"`), a colour as in CSS (`"#b3541e"`) / jede Eigenschaft |
| `GTK_GET_PROPERTY$`, `GTK_GET_PROPERTY_INT`, `GTK_GET_PROPERTY_FLOAT`, `GTK_GET_PROPERTY_BOOL` `(widget, name)` | read a property / lesen |
| `GTK_CSS(css, name = "")` | CSS for all windows; with a name it replaces the previous CSS of that name / für alle Fenster, mit Namen ersetzt sie die vorige |
| `GTK_SET_SETTING(name, value)`, `GTK_GET_SETTING$(name)` | GTK settings (`gtk-application-prefer-dark-theme`, `gtk-theme-name` ...) / Einstellungen von GTK |
| `GTK_WINDOW_SET_FULLSCREEN(window, on)` | full screen / Vollbild |
| `GTK_WINDOW_SET_PARENT(window, parent = NIL, modal = FALSE)`, `GTK_WINDOW_GET_PARENT(window)` | keeps the window above `parent` (centred on it when first shown, closes with it); `modal` blocks `parent` meanwhile; NIL = free / über einem anderen Fenster |
| `GTK_WINDOW_SET_SIZE(window, width, height)`, `GTK_WINDOW_GET_WIDTH(window)`, `GTK_WINDOW_GET_HEIGHT(window)` | the size to remember until the next start (without the window manager's border) / Größe |
| `GTK_WINDOW_SET_POSITION(window, x, y)`, `GTK_WINDOW_GET_X(window)`, `GTK_WINDOW_GET_Y(window)` | the place on the screen / Lage |
| `GTK_WINDOW_SET_MAXIMIZED(window, on)`, `GTK_WINDOW_GET_MAXIMIZED(window)` | the window manager does it, not at once / maximieren |
| `GTK_WINDOW_SET_ICON(window, icon)`, `GTK_WINDOW_GET_ICON$(window)` | an image file or an icon name (`"text-editor"`); `""` = none / Fenstersymbol |
| `GTK_ADD_CLASS(widget, class)`, `GTK_REMOVE_CLASS(widget, class)` | CSS classes |
| `GTK_BUILDER(source) AS GTKBUILDER` | a Glade/Cambalache UI from a file or text; `<signal handler="x">` becomes tag `x` / Oberfläche laden |
| `GTK_BUILDER_GET(builder, id) AS GTKWIDGET` | a widget by id |
| `GTK_BUILDER_FREE(builder)` | free the UI (its widgets stay) / freigeben |
| `GTK_MESSAGE$(parent, text, kind = "info")` | `info`, `warning`, `error`, `question`; returns `ok`, `yes`, `no` or "" |
| `GTK_INPUT$(parent, text, value = "", title = "")` | asks for a line of text, `value` given in advance; "" = cancelled. The buttons speak the language of GTK / fragt nach einer Zeile Text |
| `GTK_COLOR_CHOOSE$(parent, color = "", title = "")`, `GTK_FONT_CHOOSE$(parent, font = "", title = "")` | the colour or font dialog of GTK, value given in advance; "" = cancelled. Runs like `GTK_DIALOG_RUN` (0 = cancel, 1 = OK) / Farb- oder Schriftwahl als Dialog |
| `GTK_DIALOG(parent, title, buttons, width = -1, height = -1) AS GTKWIDGET` | a dialog of your own, modal above `parent`; `GTK_ADD` puts widgets into it, an entry presses the last button with Enter / ein eigener Dialog |
| `GTK_DIALOG_RUN(dialog) AS INTEGER` | shows it and waits (signals keep coming): the index of the button from 0, -1 = closed or Escape; then hidden, can be shown again until `GTK_FREE` / zeigt und wartet |
| `GTK_DIALOG_RESPOND(dialog, index)` | ends it as if button `index` had been pressed (-1 = closed), e.g. from a callback / beendet ihn |
| `GTK_DIALOG_RUNNING() AS GTKWIDGET` | the innermost running dialog (also `GTK_INPUT$`), otherwise NIL / der laufende Dialog |
| `GTK_FILE_OPEN$(parent, title = "", filter = "", folder = "")` | the system file chooser; filter `"Text\|*.txt;*.md"`; opens in `folder` if it exists, otherwise the system decides; "" = cancelled |
| `GTK_FILE_SAVE$(parent, title = "", name = "", filter = "", folder = "")` | the same for saving, asks before overwriting |
| `GTK_FILES_OPEN(parent, title = "", filter = "", folder = "") AS ARRAY OF STRING` | several files at once; an empty array = cancelled / mehrere Dateien auf einmal |
| `GTK_FOLDER_OPEN$(parent, title = "", folder = "")` | chooses a folder; "" = cancelled / einen Ordner wählen |

### A table / Eine Tabelle

```basic
DIM t AS GTKWIDGET = GTK_TABLE(["Datei", "Größe"])
DIM ordner AS INTEGER = GTK_TABLE_ADD(t, ["Bilder"])
GTK_TABLE_ADD(t, ["Bild10.png", 300], ordner)
GTK_TABLE_ADD(t, ["Bild2.png", 120], ordner)
GTK_TABLE_SORT(t, 0)                          ' Bild2 before Bild10
GTK_TABLE_EXPAND(t, ordner)
GTK_ADD(rollbar, t)
' later: GTK_GET_SELECTED(t) is the number GTK_TABLE_ADD returned
```

### A dialog of your own / Ein eigener Dialog

```basic
DIM d AS GTKWIDGET = GTK_DIALOG(fenster, "Person", ["_Abbrechen", "_Speichern"])
DIM name AS GTKWIDGET = GTK_ENTRY("Anna")
GTK_ADD(d, GTK_LABEL("Name:"))
GTK_ADD(d, name)
IF GTK_DIALOG_RUN(d) = 1 THEN PRINT "gespeichert: "; GTK_GET_TEXT$(name)
DIM ort AS STRING = GTK_INPUT$(fenster, "Wie heißt der Ort?", "Erfurt")
```

### Radio buttons / Radioknöpfe

```basic
DIM klein AS GTKWIDGET = GTK_RADIO("_Klein")
DIM mittel AS GTKWIDGET = GTK_RADIO("_Mittel", klein)
DIM gross AS GTKWIDGET = GTK_RADIO("_Groß", klein, TRUE)
FUNCTION gewechselt(w AS GTKWIDGET) AS BOOLEAN
    IF GTK_GET_CHECKED(w) THEN PRINT "Größe "; GTK_GET_SELECTED(w)
    RETURN FALSE
END FUNCTION
GTK_CONNECT(klein, "toggled", gewechselt)    ' each button of the group
GTK_CONNECT(mittel, "toggled", gewechselt)
GTK_CONNECT(gross, "toggled", gewechselt)
GTK_SET_SELECTED(klein, 0)                   ' 0 = Klein, the first made
```

A group always has exactly one selected button. A change raises `toggled`
twice -- for the button that loses the mark and for the one that gets it --,
so a function reads `GTK_GET_CHECKED`. `GTK_SET_SELECTED`, `GTK_SET_CHECKED`
and `GTK_RADIO(..., checked)` raise it as well. Radio buttons from a Glade UI
(`group` property) work the same. / Eine Gruppe hat immer genau einen
gewählten Knopf. Ein Wechsel meldet `toggled` zweimal, beim Knopf, der die
Marke verliert, und bei dem, der sie bekommt -- die Funktion fragt
`GTK_GET_CHECKED`. Auch Knöpfe aus einer Glade-Oberfläche gehen so.

### Drawing / Zeichnen

```basic
DIM c AS GTKWIDGET = GTK_CANVAS()
DIM x AS FLOAT = 60
FUNCTION malen(w AS GTKWIDGET) AS BOOLEAN
    GTK_DRAW_RECT(0, 0, GTK_GET_WIDTH(w), GTK_GET_HEIGHT(w), "#fffdf7")
    GTK_DRAW_LINE(60, 60, x, 120, "#b3541e", 2)
    GTK_DRAW_CIRCLE(x, 120, 14, "#b3541e")
    RETURN FALSE
END FUNCTION
FUNCTION bewegt(w AS GTKWIDGET) AS BOOLEAN
    x = GTK_EVENT_GET_X()
    GTK_REDRAW(w)
    RETURN TRUE
END FUNCTION
GTK_CONNECT(c, "draw", malen)
GTK_CONNECT(c, "motion-notify-event", bewegt)
```

The function draws everything, each time: GTK calls it when the area is
exposed, after `GTK_REDRAW`, for `GTK_SNAPSHOT` and for `GTK_CANVAS_SAVE`.
Nothing is kept between two calls. A click gives the area the keyboard. /
Die Funktion zeichnet jedes Mal alles; behalten wird nichts. Ein Klick
gibt der Fläche die Tastatur.

Errors name the command (`GTK_SET_PROPERTY: GtkEntry hat keine
Eigenschaft 'x'`); a freed handle says so like every built-in one. A widget
of a closed window can still be asked; what GTK cleared while destroying it
(the text of a menu item) is empty. / Ein Widget eines geschlossenen
Fensters lässt sich weiter fragen.

Examples / Beispiele: `examples/223_gtk_modul.dh` (both loops, next to a
raylib window), `examples/224_gtk_notizen.dh` (menu, text area, file
chooser, Glade dialog, CSS). Design and measurements / Entwurf und
Messungen: `docs/intern/entwurf-modul-gtk.md`. Tests:
`tests/pruef/werkzeugkette/modul_gtk.dhtest`.
