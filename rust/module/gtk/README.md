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
| `GTK_SCROLLED()` | scrolled area / Rollbereich |
| `GTK_FRAME(label = "")` | frame / Rahmen |
| `GTK_ADD(parent, child, expand = FALSE)` | into a box or container / hinein |
| `GTK_ATTACH(grid, child, column, row, width = 1, height = 1)` | into the grid / ins Raster |
| `GTK_BUTTON(label)`, `GTK_BUTTON_CLICK(button)` | button (`_` = Alt key) / Knopf |
| `GTK_LABEL(text)` | label / Beschriftung |
| `GTK_ENTRY(text = "")` | text entry / Eingabefeld |
| `GTK_CHECKBOX(label, checked = FALSE)` | check box / Kästchen |
| `GTK_DROPDOWN(items)`, `GTK_DROPDOWN_ADD(dropdown, text)`, `GTK_DROPDOWN_CLEAR(dropdown)` | drop-down / Klappliste |
| `GTK_TEXTAREA()` | multi-line text / Textbereich |
| `GTK_SLIDER(min, max, step = 1, vertical = FALSE)` | slider / Regler |
| `GTK_SPINBUTTON(min, max, step = 1)` | spin button / Drehfeld |
| `GTK_PROGRESS()` | progress bar (value 0..1) / Fortschritt |
| `GTK_IMAGE(path)` | image from a file / Bild |
| `GTK_SEPARATOR(vertical = FALSE)` | separator / Trennlinie |
| `GTK_MENUBAR()` | menu bar / Menüleiste |
| `GTK_MENU(parent, label) AS GTKWIDGET` | a menu in a bar or menu, returns the menu / ein Menü |
| `GTK_MENU_ITEM(menu, label, tag = "", shortcut = "")` | item, `"<Control>s"`; label `"-"` = separator / Menüpunkt |
| `GTK_SET_TEXT(widget, text)`, `GTK_GET_TEXT$(widget)` | entry, label, button, check box, window title, frame, menu item, text area, progress text (drop-down: read only) |
| `GTK_SET_VALUE(widget, value)`, `GTK_GET_VALUE(widget)` | slider, spin button, progress |
| `GTK_SET_CHECKED(widget, checked)`, `GTK_GET_CHECKED(widget)` | check box |
| `GTK_SET_SELECTED(widget, index)`, `GTK_GET_SELECTED(widget)` | drop-down item, notebook page (from 0, -1 = none) |
| `GTK_SET_PROPERTY(widget, name, value)` | any GObject property; enums by name (`"center"`), flags as `"a\|b"` / jede Eigenschaft |
| `GTK_GET_PROPERTY$`, `GTK_GET_PROPERTY_INT`, `GTK_GET_PROPERTY_FLOAT`, `GTK_GET_PROPERTY_BOOL` `(widget, name)` | read a property / lesen |
| `GTK_CSS(css)` | CSS for all windows / für alle Fenster |
| `GTK_ADD_CLASS(widget, class)`, `GTK_REMOVE_CLASS(widget, class)` | CSS classes |
| `GTK_BUILDER(source) AS GTKBUILDER` | a Glade/Cambalache UI from a file or text; `<signal handler="x">` becomes tag `x` / Oberfläche laden |
| `GTK_BUILDER_GET(builder, id) AS GTKWIDGET` | a widget by id |
| `GTK_BUILDER_FREE(builder)` | free the UI (its widgets stay) / freigeben |
| `GTK_MESSAGE$(parent, text, kind = "info")` | `info`, `warning`, `error`, `question`; returns `ok`, `yes`, `no` or "" |
| `GTK_FILE_OPEN$(parent, title = "", filter = "")` | the system file chooser; filter `"Text\|*.txt;*.md"`; "" = cancelled |
| `GTK_FILE_SAVE$(parent, title = "", name = "", filter = "")` | the same for saving, asks before overwriting |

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
