# Entwurf: GTK 3 als eigenes Modul

Stand 2026-11-30. Vor dem vollen Modul steht eine Probe:
[`rust/module/gtk`](../../rust/module/gtk/src/lib.rs) (23 Befehle, ein
Handle-Typ) und [`examples/223_gtk_modul.dh`](../../examples/223_gtk_modul.dh).
Grundlage sind Schnittstelle 2 ([eigene-module.md](../eigene-module.md),
[entwurf-module-2.md](entwurf-module-2.md)) und der Vergleich der eigenen gui
mit GTK 3 ([entwurf-gui-wie-gtk.md](entwurf-gui-wie-gtk.md)). Heute geht GTK
nur über FFI ([`examples/207_gtk.dh`](../../examples/207_gtk.dh)).

**Stufe 1 ist gebaut** (2026-11-30, mit GTK 3): das Modul `gtk` 1.0 mit 61
Befehlen und zwei Handle-Typen (`GTKWIDGET`, `GTKBUILDER`), Befehle und
Beispiele im [README](../../rust/module/gtk/README.md), Handbuch
[eigene-module.md](../eigene-module.md#das-modul-gtk), Beispiele
[`223_gtk_modul.dh`](../../examples/223_gtk_modul.dh) (beide Schleifen) und
[`224_gtk_notizen.dh`](../../examples/224_gtk_notizen.dh) (Menü,
Textbereich, Dateiwahl, Glade-Dialog, CSS), Prüfsammlung
[`modul_gtk.dhtest`](../../tests/pruef/werkzeugkette/modul_gtk.dhtest)
(grün unter Windows mit dem GTK aus Inkscape und unter Linux mit WSLg und
mit `xvfb-run`; ohne GTK überspringt sich der Fall mit Fenstern). Release
und Modul-Probe bauen es wie `qr` (`modul_gtk`). Gegen den Plan unten wich
ab:

- **Namen nach [builtins-namen.md](../builtins-namen.md)**: `GTK_GET_TEXT$`
  statt `GTK_TEXT$`, `GTK_BUTTON_CLICK`, `GTK_GET_WIDTH`, `GTK_BUILDER_GET`
  statt `GTK_OBJECT`, `GTK_SET_PROPERTY` und vier Leser
  (`GTK_GET_PROPERTY$`, `_INT`, `_FLOAT`, `_BOOL`) statt `GTK_SET`/`GTK_GET`.
  Werte haben je Sorte einen festen Typ: `GTK_GET_VALUE` (FLOAT: Regler,
  Drehfeld, Fortschritt), `GTK_GET_CHECKED` (BOOLEAN), `GTK_GET_SELECTED`
  (INTEGER: Klappliste, Reiter) -- eine Stelle als FLOAT taugte nicht als
  Index.
- **Die Art eines Widgets kommt aus seinem GType** (`g_type_is_a`, Unterart
  vor Eltern: Drehfeld vor Eingabefeld, Kästchen vor Knopf), nicht aus dem
  Befehl, der es anlegte -- so gehen Widgets aus einer Oberflächendatei wie
  selbst angelegte, und `GTK_GET_TYPE$` nennt den Typ.
- **Signale aus Glade:** `GTK_BUILDER` verbindet jedes `<signal
  handler="x">` mit dem Kennwort `x` (`gtk_builder_connect_signals_full`).
- **Fenster zählen**, wenn das Modul sie anlegt oder `GTK_BUILDER_GET` sie
  holt; Dialoge (`GtkDialog`) nie -- ein verborgener Dialog aus einer
  Oberfläche hielte `GTK_MAIN` sonst ewig offen.
- **Suche nach GTK:** `GTK_INIT` mit Ordner oder `DHRT_GTK_PATH` sucht nur
  dort (so prüft der Test „ohne GTK“ auch auf einem Linux mit GTK); sonst
  neben dem Modul in `gtk3/bin` (dort läge eine mitgegebene Laufzeit), dann
  im Suchweg des Systems, unter macOS in Homebrew. Die Krücke der Probe
  (Inkscape) ist weg; der Test nimmt Inkscape selbst, wenn es da ist.
- Ein unbekanntes Signal prüft das Modul vorher (`g_signal_parse_name`) --
  sonst meldete GLib zusätzlich `CRITICAL` auf stderr.

Gefunden beim Bauen:

- **Unter Windows bricht GTK den Prozess ab** („Bail out!“), sobald es ein
  SVG-Sinnbild braucht (das Häkchen eines Kästchens): GTK lädt dafür selbst
  einen Bildlader aus `lib/gdk-pixbuf-2.0`, und der findet `librsvg` nicht,
  weil der GTK-Ordner nicht im DLL-Suchweg steht. Das eigene Laden mit
  `LOAD_WITH_ALTERED_SEARCH_PATH` reicht dafür nicht; das Modul setzt den
  Ordner vorher mit `SetDllDirectoryW`. Die Probe sah das nicht, weil sie
  kein Kästchen hatte.
- **Was GTK beim Zerstören abräumt, ist danach leer**: der Text eines
  Menüpunkts gehört seinem Kind, und das ist mit dem Fenster weg
  (`GTK_GET_TEXT$` liefert ""); eine Beschriftung behält ihren Text.
  Das Handle bleibt gültig, kein Absturz.
- `notify::value` gibt es an einem Regler nicht (der Wert liegt in seinem
  `GtkAdjustment`); `value-changed` nehmen. `notify::<eigenschaft>` geht für
  jede echte Eigenschaft des Widgets.
- Meldungen des Moduls stehen deutsch und englisch in `doku!`; englisch
  erscheinen sie wie jede Meldung nur ungefangen -- im `CATCH` bleibt der
  Text deutsch.

Seit 2026.57 stehen `gtk` und `gtk4` im Paketverzeichnis (ZIP am Release
v2026.57). Offen nach Stufe 1: macOS (nicht ausprobiert), die Windows-Laufzeit als
Paket und die Punkte 3 bis 5 der Reihenfolge (Punkt 2 ist seit
2026-12-02 gebaut, siehe [Stufe 2 gebaut](#stufe-2-gebaut-laufzeit)).

## Ergebnis in Kürze

- **Es geht, und zwar mit der Schnittstelle, wie sie ist.** Fenster, Knopf,
  Eingabefeld, Beschriftung, Kiste und Raster als Handles; ein Signal ruft
  eine FUNCREF des Programms; ein Meldungsdialog. Ausprobiert unter Windows
  (GTK 3.24.51 aus Inkscape) und unter Linux (WSLg, GTK 3.24.41 des Systems),
  macOS nicht.
- **GTK wird erst zur Laufzeit geladen** (`libloading` und eine eigene Tafel
  der C-Funktionen), nicht beim Bau gebunden und ohne gtk-rs. Das Modul baut
  in 2 s auf jedem Läufer, ohne GTK, pkg-config oder Importbibliotheken;
  `libgtk.so` hängt nur an libc. Fehlt GTK, sagt `GTK_INIT` das in einem
  Satz.
- **Beide Schleifen tragen**, auch neben einem raylib-Fenster im selben
  Faden: `GTK_MAIN` (mit einem Handler) blockiert und ruft zurück, `GTK_ITERATE` pumpt
  aus der Schleife des Programms und liefert Signale als Ereignisse. Stufe 1
  bekommt beide.
- **Drei Lücken der Schnittstelle** zeigten sich: eine FUNCREF lässt sich
  nicht über den Befehl hinaus halten, ein Modul kennt die Nummer seiner
  eigenen Handles nicht, und ob ein Rückruf verschachtelt rufen darf, ist
  nicht festgelegt. Die Probe umgeht alle drei (Kennwörter statt Funktionen
  je Signal, Signale im Rückruf werden angestellt). Dazu zwei Lücken der
  Laufzeit: `melden` weckt `WINDOW_WAIT_EVENTS` nicht, und `--export` nimmt
  die GTK-Laufzeit nicht mit (beide gebaut 2026-12-02, dazu der GLib-Wecker
  im Modul: [Stufe 3](#stufe-3-gebaut-der-glib-wecker)).
- **Das Schwierige ist die Verteilung unter Windows**: GTK braucht dort
  45 DLLs mit 29,4 MB (gemessen), dazu Sinnbilder und Bildlader, und es gibt
  keinen fertigen GTK-3-Bau zum Mitgeben.
- **Wofür es sich lohnt:** Linux-Programme, die wie der Desktop aussehen
  sollen, vorhandene Glade-Oberflächen, und Bibliotheken, die es nur als
  GTK-Widget gibt (WebKitGTK, GtkSourceView, VTE). Für Spiele, für
  Programme, die überall gleich laufen sollen, für die Spielwiese und für
  Tests bleibt die eigene gui besser.

## GTK 3 oder GTK 4

| | GTK 3 | GTK 4 |
|---|---|---|
| Stand | 3.24, nur noch Fehlerbehebungen; die C-Schnittstelle ändert sich seit Jahren nicht | 4.24 (Herbst 2026), wird ausgebaut |
| Rust-Anbindung | gtk-rs 0.18.2 (Dez. 2024) ist die letzte; `gtk`, `gdk`, `gtk-sys` & Co. sind als nicht gepflegt gemeldet (RUSTSEC-2024-0413 bis -0420) | gtk4-rs 0.11.x, gepflegt (0.11.4 im Juni 2026) |
| Linux | auf praktisch jedem Desktop installiert (Ubuntu 24.04: `libgtk-3-0t64`) | auf neuen Desktops da, auf älteren oder schlanken nicht immer |
| Windows | MSYS2 (`mingw-w64-ucrt-x86_64-gtk3`), seit gvsbuild 2026.10.0 auch ein fertiges ZIP (319 MB, MSVC; beim Schreiben dieses Entwurfs übersehen, nachgetragen 2026-11-30), oder aus einem Programm, das es mitbringt (Inkscape) | gvsbuild bietet ein fertiges ZIP (299 MB, samt libadwaita, Sinnbildern) und `winget` |
| Schleife | `gtk_main`, `gtk_main_iteration_do`, `gtk_dialog_run` (blockierend) | kein `gtk_main`; `g_main_context_iteration` oder `GtkApplication`; Dialoge nur noch ohne Warten (Antwort über Signal) |
| Bauweise | Kisten mit `pack_start(dehnen, füllen)`, Raster, Menüleisten, `GtkTreeView` | `gtk_box_append` und Ausrichtung je Widget, Menüs als Modell, Listen über `GtkListView` + Fabriken |
| Zeichnen | Cairo in der CPU | GPU (OpenGL/Vulkan), unter Windows schwerer |

**Was man mit GTK 3 gewinnt:** es ist auf jedem Linux schon da, die
Schnittstelle ist einfach und still (ein blockierender Dialog ist ein
Aufruf), und Glade-Dateien, Anleitungen und Beispiele gibt es dafür am
meisten. **Was man verliert:** es entwickelt sich nicht mehr; neue
Bibliotheken (libadwaita, neue Portale) gibt es nur für GTK 4; unter
Windows muss man die Laufzeit selbst bauen oder aus MSYS2 zusammensuchen.

**Die Rust-Frage stellt sich nicht:** die Probe benutzt keine Anbindung,
sondern lädt die Bibliothek und nimmt die Funktionen über eine eigene Tafel
(`tafel!` in `lib.rs`), wie `DECLARE … LIB` es tut. Das hat sich bewährt:

- kein Bau gegen GTK -- der Workflow `modul.yml` baut das Modul auf allen
  Systemen ohne GTK, und `cargo audit` sieht keine ungepflegten Crates;
- nur die Funktionen, die das Modul wirklich ruft (die Probe: 39);
- eine Laufzeit ohne GTK ergibt einen Satz, nicht „Die Anwendung konnte
  nicht gestartet werden“ des Betriebssystems;
- der Preis: die Signaturen stehen von Hand da, ohne Prüfung durch den
  Compiler. Für die stabile C-Schnittstelle von GTK 3 ist das tragbar; ein
  Fehler fällt sofort in der Probe auf.

**Empfehlung:** Stufe 1 mit GTK 3, wie gewünscht -- es ist das, was auf
Linux überall läuft. Den Entwurf so halten, dass ein Modul `gtk4` danach
dieselben Befehle mit einer anderen Tafel bekommen kann (Handles, Signale
mit Kennwort, zwei Schleifen sind dort gleich). Ein Bau über gtk-rs käme
erst mit GTK 4 in Frage, und auch dort kostet er den Bau ohne GTK.

## Die Schleife

### Was gebaut ist

```text
GTK_MAIN(handler)   gtk_main laeuft im Befehl; jedes Signal ruft
                    handler(tag$, signal$) ueber DhApi::rufen. TRUE als
                    Antwort heisst fuer GTK "erledigt" (delete-event:
                    nicht schliessen). Das letzte Fenster beendet GTK_MAIN
                    von selbst, GTK_QUIT() vorher.
GTK_ITERATE()       arbeitet ab, was ansteht (hoechstens 1000 Schritte), und
                    kehrt zurueck; Signale werden Ereignisse:
                    MODULE_EVENT_NEXT("gtk"), Art = Signal, Daten = tag.
```

Ein Signal, das ausgelöst wird, während kein `GTK_MAIN` läuft (auch eines,
das ein Befehl des Programms selbst auslöst, `GTK_BUTTON_CLICK` oder
`GTK_SET_TEXT` → `changed`), wird immer ein Ereignis. Die Wahl liegt also
beim Programm, nicht bei jedem Signal.

Ein Rückruf an GTK hat je Signal eine andere Form (`clicked`: Objekt,
Daten; `delete-event`: Objekt, Ereignis, Daten -> gboolean). Die Probe
verbindet mit `G_CONNECT_SWAPPED`: dann kommen die Daten **zuerst**, und
eine einzige Funktion `signal_kam(daten, a, b) -> gboolean` passt auf jedes
Signal mit bis zu zwei weiteren Argumenten. Signale mit Werten (`value-
changed` eines Reglers) liest das Programm danach über eine Abfrage.

### Gemessen (Windows 11, GTK 3.24.51, dhrt 2026.56)

| | `GTK_MAIN` mit Handler | `GTK_ITERATE` + Ereignisse |
|---|---|---|
| echte Mausklicks (3 Klicks über `SendInput`) | 3 von 3 gerufen | 3 von 3 als Ereignis |
| raylib-Fenster daneben | steht still (kein `FLIP`), gilt aber nach > 5 s **nicht** als „reagiert nicht“ (`IsHungAppWindow` FALSE) -- GDK holt alle Nachrichten des Fadens ab | läuft weiter: 660 Bilder in 11,0 s (60/s); 3 Klicks ins raylib-Fenster kommen als `MOUSE_HIT` an |
| GTK-Fenster an der Titelleiste ziehen | -- | die Schleife steht für die ganze Dauer (2507 ms gezogen, längste Lücke 2515 ms): Windows zieht in einer eigenen Schleife |
| Signal im Rückruf (`GTK_BUTTON_CLICK` im Handler) | angestellt, nach dem Rückruf gerufen | ein Ereignis wie jedes |
| Fehler im Handler | beendet `GTK_MAIN`, kommt als Fehler des Befehls, `TRY` fängt ihn | ein gewöhnlicher Fehler im Programm |
| Maschinencode | `GTK_MAIN` hat einen `FUNCREF`-Parameter, läuft also nie in einem Maschinencode-Bereich | `GTK_ITERATE` ruft keinen Drachenhauch-Code |
| `GTK_INIT` | 400--425 ms (drei Läufe, 45 DLLs aus `Program Files`); das erste Fenster ist nach 75--80 ms zu sehen | |

Unter Linux (WSLg) liefen dieselben Proben ohne Unterschied im Ergebnis;
ohne Bildschirm (`DISPLAY` und `WAYLAND_DISPLAY` leer) liefert `GTK_INIT`
FALSE. Die Messungen mit raylib daneben gibt es dort nicht (die gebaute
Laufzeit war ohne Grafik).

### Was daraus folgt

- **Ein reines GTK-Programm nimmt `GTK_MAIN`**: kein Bild wird umsonst
  gezeichnet, Dialoge und Ziehen laufen in GTKs eigener Schleife (GDK hält
  sie auch beim Ziehen am Leben).
- **Wer GTK neben `SCREEN` oder der gui will, pumpt mit `GTK_ITERATE`** in
  seiner Bildschleife. Das Ziehen eines Fensters hält dann alles an -- wie
  heute schon beim Ziehen des raylib-Fensters unter Windows.
- **`WINDOW_WAIT_EVENTS` und `GTK_ITERATE`**: `melden` weckt das Warten von
  `FLIP` nicht (`leerlauf.rs` kennt nur die eigene Frist). Unter Windows
  landen die Nachrichten des GTK-Fensters in derselben Warteschlange des
  Fadens und wecken GLFW vermutlich ohnehin (nicht gemessen); unter Linux
  hat GTK eine eigene Verbindung zum Bildschirm, ein Klick bliebe bis zur
  Frist liegen. Abhilfe in der Laufzeit, ohne Änderung der Schnittstelle:
  `ereignis_ablegen` weckt den Leerlauf (`glfwPostEmptyEvent`) -- gebaut
  2026-12-02, hilft aber nur Modulen mit eigenem Faden: GTK läuft im
  Faden des Programms und meldet erst, wenn `GTK_ITERATE` nach `FLIP`
  dran ist. Dafür kam der GLib-Wecker im Modul; siehe
  [Stufe 3 gebaut](#stufe-3-gebaut-der-glib-wecker).
- **macOS** ist offen: Cocoa will GTK im Hauptfaden, und raylib/GLFW
  beanspruchen dieselbe `NSApplication`. Ein reines GTK-Programm geht dort
  wahrscheinlich, GTK neben `SCREEN` vielleicht nicht. Vor Stufe 1 auf einem
  Mac ausprobieren.

## Widgets, Signale, Layout, Dialoge

**Ein Handle-Typ für alles** (`GTKWIDGET`), die Art merkt sich das Modul.
GTK kennt seine Vererbung selbst; im Programm genügt ein Typ, und
`GTK_ADD` fragt, ob der Behälter Kinder nimmt. Das Modul hält eine eigene
Referenz (`g_object_ref_sink`): ein Widget eines geschlossenen Fensters lässt
sich weiter fragen (`GTK_GET_TEXT$` einer Beschriftung liefert ihren Text), nur
nicht mehr anzeigen. `GTK_FREE` zerstört das Widget und gibt die Referenz
ab; danach meldet die Laufzeit den Grabstein wie bei jedem Handle
(„das GTKWIDGET-Handle 0 wurde mit GTK_FREE freigegeben“).

**Signale mit Kennwort.** `GTK_CONNECT` mit Widget, Signal und Kennwort (`"speichern"`); der
Handler bekommt `("speichern", "clicked")`. Eine Funktion je Signal
(`GTK_CONNECT` mit `speichern` statt `"speichern"`) wäre schöner, geht aber mit
Schnittstelle 2 nicht -- siehe unten. Ein Signal, das es an dem Widget
nicht gibt, ist ein Fehler (`g_signal_connect_data` liefert 0).

**Layout** wie in GTK, nicht wie in der gui: Kiste (`GTK_BOX`, waagrecht
oder senkrecht, `GTK_ADD` mit `expand`) und Raster (`GTK_GRID`,
`GTK_ATTACH` mit Spalte und Zeile); keine Koordinaten. Das ist der
größte Unterschied für Leute, die die gui kennen, und der Grund, warum der
Form-Designer des Studios für GTK nicht taugt -- dafür gibt es Glade bzw.
Cambalache.

**Dialoge** blockieren über `gtk_dialog_run`: `GTK_MESSAGE$(fenster, text,
"question")` liefert `"yes"`/`"no"`. Die Funktion von GTK ist variadisch
(`gtk_message_dialog_new(..., format, ...)`); Rust ruft sie als
`unsafe extern "C" fn(..., *const c_char, ...)` mit `"%s"` und dem Text --
so kann im Text kein `%` stören. Während der Dialog wartet, laufen Signale
weiter (eine eigene Schleife in GTK).

### Stufe 1

Aus der Probe übernommen: `GTK_INIT`, `GTK_VERSION$`, `GTK_WINDOW`,
`GTK_BOX`, `GTK_GRID`, `GTK_ATTACH`, `GTK_ADD`, `GTK_BUTTON`, `GTK_ENTRY`,
`GTK_LABEL`, `GTK_SET_TEXT`, `GTK_TEXT$`, `GTK_SHOW`, `GTK_CONNECT`,
`GTK_TIMEOUT`, `GTK_MAIN`, `GTK_QUIT`, `GTK_ITERATE`, `GTK_WINDOW_COUNT`,
`GTK_MESSAGE$`, `GTK_FREE`. Neu:

| Was | Warum |
|---|---|
| `GTK_BUILDER` (Datei oder Text) + `GTK_OBJECT` (Builder, id) | ganze Oberflächen aus Glade/Cambalache (`gtk_builder_new_from_string`) -- mit zwei Befehlen der größte Teil von GTK, ohne je Widget einen Befehl |
| `GTK_SET` (Widget, Eigenschaft, Wert) / `GTK_GET…` | jede GObject-Eigenschaft (`sensitive`, `tooltip-text`, `visible`, `xalign` …) über `g_object_set_property`; den Typ liefert `g_object_class_find_property`, das Modul wandelt den Wert des Programms danach |
| Kästchen, Klappliste (`GtkComboBoxText`), Textbereich (`GtkTextView`), Regler, Drehfeld, Fortschritt | was ein Formular braucht |
| Menüleiste und Menü | eine Anwendung ohne Menü ist keine |
| Datei wählen (`GtkFileChooserNative`) | der echte Dialog des Systems -- auch unter Windows |
| `GTK_CSS` (Text) | Aussehen über `GtkCssProvider` |

Später (Stufe 2): Listen und Tabellen (`GtkTreeView` mit `GtkListStore` --
eine große Schnittstelle, die erst lohnt, wenn jemand sie braucht),
Zeichenfläche (`GtkDrawingArea` mit einem `IMAGE` des Programms über
Schnittstelle 2e), Ziehen und Ablegen.

## Verteilung

### Windows

Gemessen am laufenden Beispiel (`Get-Process … .Modules`): GTK 3 lädt
**45 DLLs mit 29,4 MB**. Die größten: `libgtk-3-0.dll` 7,2 MB,
`libstdc++-6.dll` 2,5 MB, `libgio-2.0-0.dll` 1,9 MB, `libepoxy-0.dll`
1,8 MB, `libglib-2.0-0.dll` 1,6 MB, `libharfbuzz-0.dll` 1,5 MB,
`libgdk-3-0.dll` 1,4 MB. Dazu Dateien, die GTK zur Laufzeit liest (Größen
aus dem Inkscape-Bau): Sinnbilder `share/icons/Adwaita` 5,0 MB (ein Teil
genügt), Bildlader `lib/gdk-pixbuf-2.0` 4,4 MB, `share/glib-2.0/schemas`
mit `gschemas.compiled` (sonst stürzt die Dateiwahl ab), deutsche
Übersetzung `gtk30.mo` 0,1 MB. Zusammen also gut 35 MB, gepackt etwa die
Hälfte -- mehr als dhrt selbst (rund 45 MB).

Woher:

| Quelle | Bewertung |
|---|---|
| MSYS2, `pacman -S mingw-w64-ucrt-x86_64-gtk3`, dann die DLLs nach `ldd` einsammeln | der übliche Weg, in einem Workflow automatisierbar; MinGW-Bau wie bei Inkscape |
| gvsbuild: seit 2026.10.0 ein fertiges ZIP `GTK3_Gvsbuild_…_x64.zip` (319 MB), sonst selbst bauen (`gvsbuild build gtk3`, Visual Studio) | MSVC-Bau, ohne MSYS2 und ohne `ldd`; gemessen ist er nicht (die Messung für GTK 4 aus demselben Release steht in [entwurf-modul-gtk4.md](entwurf-modul-gtk4.md#windows)) |
| Inkscape | gut zum Ausprobieren (die Probe und `207_gtk.dh` nehmen es), aber keine Quelle zum Weitergeben |

Lizenz: GTK, GLib, Pango, ATK, gdk-pixbuf, fribidi, libiconv, libintl
LGPL-2.1+; cairo LGPL-2.1 oder MPL-1.1; harfbuzz, pixman, libepoxy MIT;
freetype FTL; libpng, zlib, pcre2, expat freizügig; libstdc++/libgcc GPL mit
Laufzeit-Ausnahme. Als eigene DLLs gelinkt ist LGPL für jedes Programm
erlaubt; mitzugeben sind die Lizenztexte und ein Weg zu den Quellen (bei
MSYS2: die Quellpakete der Fassung). `installer/lizenzen.dh` sammelt das
für die Laufzeit; ein GTK-Paket bräuchte eine eigene Liste.

### Linux

Das System hat GTK 3 (`libgtk-3.so.0`). Das Modul bringt nichts mit und
hängt beim Bau an nichts (`ldd libgtk.so`: libc, libgcc_s). Ein Paket
bräuchte höchstens den Hinweis auf `libgtk-3-0`.

### macOS

`brew install gtk+3` legt GTK nach `/opt/homebrew/lib`; die Probe sucht dort
(nicht ausprobiert). Für ein weitergegebenes Programm müsste man die
dylibs ins Bundle kopieren und ihre Einbindepfade umschreiben
(`install_name_tool`, `dylibbundler`) und alles mitsignieren -- ein eigenes
Stück Arbeit, und das Hauptfaden-Problem oben kommt dazu.

### Was `dhrt --export` tun müsste

Bis 2026-12-01 kopierte `--export` die Bibliothek des Moduls neben die Exe
(`main.rs`, Schritt 4a'), nicht aber die GTK-Laufzeit. Vorschlag (1 und 2
gebaut, mit dem Ordner `gtk3` statt `gtk3-laufzeit`):

1. **Beilagen eines Moduls**: ein Paket nennt in `paket.json` Ordner, die zur
   Bibliothek gehören (`"beilagen": ["gtk3-laufzeit"]`, je System im
   Unterordner wie die Bibliothek). `--export` kopiert sie mit, `dhrt paket
   hole` holt sie mit.
2. **Das Modul sucht zuerst neben sich** (`<ordner des moduls>/gtk3-laufzeit/
   bin`), dann `DHRT_GTK_PATH`, dann den Suchweg des Systems. Den eigenen
   Ordner findet ein Modul selbst (`GetModuleHandleExW` mit einer eigenen
   Adresse, `dladdr`); bequemer wäre er in der `DhApi`.
3. **Die Laufzeit-DLLs als eigenes Paket** (`drachenhauch-gtk3-laufzeit-
   windows.zip`), gebaut in einem Workflow aus MSYS2 -- nicht in jedem
   Release des Moduls neu, und nur für Windows.

## Was der Schnittstelle fehlt

Gefunden beim Bauen der Probe, in der Reihenfolge ihres Gewichts:

1. **Eine FUNCREF halten.** `rufen` nimmt nur ein Argument des laufenden
   Befehls. Ein `GTK_CONNECT` mit Funktion müsste sie
   aber bis zum Signal aufheben. Vorschlag für Schnittstelle 3:
   `funktion_halten(ruf, stelle) -> id`, `rufen_gehalten(ruf, id, args, n,
   aus)` (weiter nur während eines Befehls des Moduls und in dessen Faden)
   und `funktion_loslassen(id)`. Dann muss die Laufzeit wissen, welche
   Befehle gehaltene Funktionen rufen (heute schließt sie es aus dem
   `FUNCREF`-Parameter): `GTK_ITERATE` hätte keinen, riefe aber Code --
   also eine eigene Angabe, etwa eine Tafel der Befehle, die Code rufen.
2. **Die Nummer eines eigenen Handles.** `gib_handle` sagt dem Modul nicht,
   welche Nummer die Laufzeit vergeben hat, und weder `rufen` noch `melden`
   können ein Handle übergeben. Darum kommt im Handler ein Kennwort an und
   nicht das Widget. Vorschlag: eine Art `HANDLE` in `DhArg` (Art + Nummer)
   für Argumente von `rufen` und eine Abfrage `handle_nummer(zeiger)`; ein
   Ereignis könnte die Nummer als Text tragen.
3. **Verschachtelte Rückrufe** sind nicht festgelegt: darf ein Modul
   `rufen` mit demselben `DhRuf` aufrufen, während schon ein `rufen` darauf
   läuft (der Handler löst über einen anderen Befehl ein Signal aus)? Die
   Probe vermeidet es und stellt solche Signale hinten an -- dafür geht ihre
   Antwort an GTK verloren (immer FALSE). Festlegen und in
   `eigene_module.dhtest` prüfen.

   **1 bis 3 gebaut 2026-12-02** als Schnittstelle 3
   ([entwurf-module-3.md](entwurf-module-3.md)). `GTK_CONNECT` und
   `GTK_TIMEOUT` nehmen jetzt auch eine Funktion; das Signal ruft sie mit
   dem Widget als Handle, sofort und auch verschachtelt, ihre Antwort geht
   an GTK. Ein Widget hat genau ein Handle (das Modul führt die Nummern).
   Die Befehle, in denen GTK Signale auslöst, stehen in `ruft_code!`. Ein
   Kennwort an `GTK_MAIN` wird im Handler weiter hinten angestellt (wie
   bisher) -- wer die Antwort an GTK braucht, nimmt eine Funktion.
4. **`melden` weckt den Leerlauf nicht** (siehe Schleife) -- eine Änderung
   der Laufzeit, nicht der Schnittstelle. Gebaut 2026-12-02.
5. **Beilagen für Export und Pakete** (siehe Verteilung). Gebaut
   2026-12-02.
6. Klein: der Ordner des Moduls in der `DhApi` (das Modul kann ihn selbst
   finden, aber jedes Modul mit Beilagen bräuchte denselben Code).

Was **nicht** fehlte: Rückrufe während eines langen Befehls (GTK_MAIN läuft
beliebig lange und ruft beliebig oft), Fehler aus dem Rückruf (kommen als
Fehler des Befehls und lassen sich fangen), Ereignisse aus GTKs Schleife,
Grabsteine.

## Abwägung gegen die eigene gui

Die gui deckt nach [entwurf-gui-wie-gtk.md](entwurf-gui-wie-gtk.md) das
meiste von GTK 3 ab -- Tabellen mit 100 000 Zeilen, Dock, Stildatei,
Barrierefreiheit über AccessKit, Rechts nach links, Rechtschreibung,
Drucken. Was sie GTK voraus hat:

- sie läuft überall gleich, auch im Browser (Spielwiese), ohne 35 MB
  Laufzeit unter Windows;
- sie liegt im selben Fenster wie die Grafik (Zeichenfläche, Spiel-HUD);
- sie lässt sich ohne Bildschirm prüfen (`DHRT_FRAMES`, Bildvergleiche,
  Aufnahmen) -- für GTK gäbe es nur echte Fenster und Klicks von außen;
- das Studio entwirft sie, und die Handbücher und Bücher beschreiben sie.

Was GTK ihr voraus hat, und wofür sich das Modul wirklich lohnt:

1. **Linux-Programme, die aussehen sollen wie der Desktop**: Thema, dunkle
   Einstellung, Schriften und Skalierung des Systems, die Portale (Dateiwahl
   unter Flatpak). Wer ein Werkzeug für GNOME schreibt, will das.
2. **Bibliotheken, die es nur als GTK-Widget gibt**: WebKitGTK (eine
   Webansicht -- das stärkste Argument, die gui hat keine), GtkSourceView,
   VTE (ein Terminal), Poppler (PDF anzeigen), GStreamer-Video. Ein Modul
   mit GTK-Grundlage kann sie später einzeln aufnehmen.
3. **Vorhandene Oberflächen aus Glade/Cambalache** mit `GTK_BUILDER` laden,
   und Umsteiger, die GTK schon kennen.
4. **Mehrere echte Fenster, Ziehen aus dem Programm hinaus, Bilder über die
   Zwischenablage** -- in der gui bewusst nicht da oder nur über
   `WINDOW_OPEN`/echte Fenster.

Nicht lohnen wird es sich für Spiele, für Programme, die unter Windows,
macOS und im Browser gleich laufen sollen, und als Ersatz für die gui in
der IDE oder im Studio. **Folgerung:** GTK bleibt ein eigenes Modul neben
der Laufzeit (wie `qr`), nicht ein Teil von dhrt, mit Schwerpunkt Linux.
Der Ausbau der gui richtet sich nicht danach; was GTK kann und die gui
nicht, wandert nur dann in die gui, wenn es auch ohne GTK gebraucht wird.

## Reihenfolge

1. **Stufe 1, Modul `gtk` 1.0** (gebaut, siehe oben): die Befehle oben,
   `GTK_BUILDER`, `GTK_SET`/`GTK_GET…`, Formular-Widgets, Menüs,
   Dateiwahl, CSS; Hilfe über `doku!` deutsch und englisch; ein Fall in
   `tests/pruef/werkzeugkette/` wie `modul_qr.dhtest` (bauen, `--check` des
   Beispiels, ohne GTK die Meldung von `GTK_INIT`), auf dem Linux-Läufer
   unter `xvfb-run` auch mit Fenster. Gebaut über `modul.yml` wie `qr`.
2. **Laufzeit**: `melden` weckt den Leerlauf; Beilagen in `paket.json` und
   `--export` (gebaut, siehe unten).
3. **Windows-Laufzeit** als eigenes Paket aus MSYS2 (Lizenzliste dazu).
4. **Schnittstelle 3**: Funktionen halten, Handles als Werte, verschachtelte
   Rückrufe festgelegt -- danach `GTK_CONNECT` mit Funktion und das Widget
   im Handler.
5. Danach je nach Bedarf: `GtkTreeView`, WebKitGTK als eigenes Modul, ein
   `gtk4` mit denselben Befehlen.

## Stufe 2 gebaut: Laufzeit

2026-12-02, ohne Änderung der Schnittstelle (`ABI` bleibt 1):

- **Ein Ereignis weckt das Warten.** `nachgeladen::ereignis_ablegen` ruft
  `leerlauf::wecken`: ein `glfwPostEmptyEvent`, höchstens einmal je Bild
  und nur, solange `WINDOW_WAIT_EVENTS` an ist (unter einem Schloss mit
  `leerlauf::aus`, damit kein Wecken nach `glfwTerminate` kommt). Es zählt
  nicht als Eingabe -- kein Nachlauf, das nächste Bild darf wieder warten.
  Kommt es zwischen der Abfrage des Programms und seinem `FLIP`, bleibt das
  leere Ereignis liegen und `FLIP` kehrt sofort zurück. Prüfung:
  `eigene_module.dhtest`, „ein ereignis des moduls weckt das warten von
  flip“ (mit `COUNTER_TICKER`: vorher lag das Ereignis bis zur Frist von 3 s).
- **Was es für GTK nicht löst:** `gtk` und `gtk4` melden aus dem Faden des
  Programms, während `GTK_ITERATE` läuft -- also erst nach `FLIP`. Unter
  Windows wecken die Nachrichten der GTK-Fenster GLFW vermutlich selbst
  (dieselbe Warteschlange des Fadens, nicht gemessen); Zeitgeber
  (`GTK_TIMEOUT`) und unter Linux jede Eingabe an GTK warten bis zur Frist.
  Abhilfe im Modul: der GLib-Wecker, siehe
  [Stufe 3 gebaut](#stufe-3-gebaut-der-glib-wecker).
- **Beilagen.** Die `paket.json` neben der Bibliothek (oder eine Stufe
  höher, wenn die Bibliothek im Unterordner ihres Systems liegt) nennt
  `"beilagen"`; `--export` legt sie unter demselben Namen neben die Exe
  (`nachgeladen::beilagen_von`, `main.rs` Schritt 4a'). Eine fehlende ist
  ein Hinweis, ein Weg mit `..` oder ein absoluter eine Warnung. `dhrt
  paket hole` braucht nichts Neues: die Beilage steckt im ZIP des Pakets.
  `gtk` nennt `gtk3`, `gtk4` nennt `gtk4`; beide suchen ihren Ordner jetzt
  auch eine Stufe über dem Unterordner ihres Systems, also neben der
  `paket.json` -- so laufen Entwicklung im Paket und Export gleich.
  Prüfungen: `eigene_module.dhtest` („export nimmt die beilagen des moduls
  mit“), `modul_gtk.dhtest` und `modul_gtk4.dhtest` („eine mitgegebene
  laufzeit liegt neben der paket.json …“, ohne GTK im System prüft die
  Fehlermeldung von `GTK_INIT` die Liste der Suchorte).
- Von Hand unter Windows: Paket mit `gtk4.dll` in `windows-x86_64/` und
  dem `bin` von gvsbuild in `gtk4/gtk4/bin` -- `GTK4_INIT()` findet es ohne
  `DHRT_GTK4_PATH`, `--export` nimmt 845 MB mit, die Exe läuft.

## Stufe 3 gebaut: der GLib-Wecker

2026-12-02, in `gtk` und `gtk4` dieselbe Datei `src/wecker.rs`:

- **Laufzeit:** `melden` mit leerer Art legt nichts ab und weckt nur
  (`nachgeladen::ereignis_ablegen`, ab 2026.57); in der Crate
  `Melder::wecken()`. Eine ältere Laufzeit legte ein Ereignis mit leerer
  Art ab -- harmlos, aber sichtbar.
- **Modul:** nach jedem `GTK_ITERATE` (nicht in `GTK_MAIN`, dort wartet
  GLib selbst) ein voller Durchgang `g_main_context_prepare`/`query`/
  `check`/`dispatch` ohne Warten: `query` sagt, auf welche Dateien bzw.
  Handles GLib wartet und wann der nächste Zeitgeber fällig ist; was nach
  der Uhr schon dran ist, läuft gleich. Das geht als Auftrag an einen
  eigenen Faden, der darauf wartet (`poll` samt einer Pipe als Störer bzw.
  `WaitForMultipleObjects` samt einem Ereignis; das Handle der
  Fensternachrichten `G_WIN32_MSG_HANDLE` lässt er aus -- auf die wartet
  GLFW selbst, und aus einem fremden Faden geht es nicht) und einmal weckt.
  Dann wartet er auf den nächsten Auftrag; ein neuer stört das Warten.
  Der Faden liest nichts und ruft nichts von GTK.
- **Gemessen** (`GTK_TIMEOUT(400)` neben `WINDOW_WAIT_EVENTS(4)`): unter
  Linux (WSL, xvfb) mit Wecker nach 402 ms, ohne nach 4,4 s, für GTK 3
  und 4; unter Windows mit GTK 4 nach 401 ms, ohne bis zur Frist. GTK 3
  unter Windows weckt den Faden selbst im Takt der Schreibmarke (530 ms:
  die System-Schreibmarke der Eingabemethode schickt Nachrichten) -- dort
  kam der Zeitgeber auch ohne Wecker mal nach 404, mal nach 1199 ms; der
  Fall ist dort ausgelassen. Ein ruhiges GTK lässt `FLIP` warten (1–4
  Bilder in 1,5 s).
- **Prüfungen:** `modul_gtk.dhtest`/`modul_gtk4.dhtest`, „ein zeitgeber
  von gtk weckt das warten von flip“ (Gegenproben: `nachstellen` leer →
  `schnell FALSE`; ein Faden, der ständig weckt → `ruhig FALSE`), dazu
  „der wecker ist in gtk und gtk4 dieselbe datei“. Die CI hat unter Linux
  keine Grafik und überspringt; gemessen wird unter Windows und in der WSL.

## Ausprobieren

```text
cd rust/module/gtk
cargo build --release
copy target\release\gtk.dll ..\..\..\examples\      (Linux: libgtk.so)
cd ..\..\..\examples
dhrt run 223_gtk_modul.dh                    GTK_MAIN, von Hand bedienen
dhrt run 223_gtk_modul.dh -- --probe         drueckt sich selbst
dhrt run 223_gtk_modul.dh -- --schleife      raylib-Fenster daneben
dhrt run 224_gtk_notizen.dh                  die Anwendung
```

Unter Windows muss GTK dafür im Suchweg stehen, neben dem Modul in
`gtk3/bin` liegen oder über `DHRT_GTK_PATH` genannt sein (zum Ausprobieren
etwa der Ordner `bin` von Inkscape).

Ausgabe von `223_gtk_modul.dh -- --probe` (Windows und Linux gleich, bis auf
die Fassung):

```text
GTK 3.24.51
Hallo, Drache! (2. Gruss)
Knopf breit: TRUE
Gruesse: 2
```

## Offen

- GTK 4: Stufe 1 gebaut, siehe [entwurf-modul-gtk4.md](entwurf-modul-gtk4.md).
- Woher die Windows-Laufzeit kommt (MSYS2 im Workflow oder gvsbuild) und
  ob sie überhaupt als Paket angeboten wird -- eine Entscheidung des
  Projekts, weil damit Lizenzpflichten für fremde Bibliotheken kommen.
- macOS: auf einem Mac ausprobieren; bis dahin verspricht das Modul dort
  nichts.
- Entschieden (2026-11-30): Stufe 1 mit GTK 3; der Weg zu GTK 4 bleibt
  offen.
