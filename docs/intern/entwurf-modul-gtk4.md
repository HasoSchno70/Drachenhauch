# Entwurf: GTK 4 als eigenes Modul

Stand 2026-12-01: **Stufe 1 ist gebaut** (Abschnitt
[Stufe 1 gebaut](#stufe-1-gebaut)), das Modul liegt in
[`rust/module/gtk4`](../../rust/module/gtk4/README.md). Nachfolger von
[entwurf-modul-gtk.md](entwurf-modul-gtk.md) (GTK 3). Bis 2026-11-30 stand
hier zuerst eine Probe (35 Befehle, Präfix `GTK4_`, Handle-Typ
`GTK4WIDGET`, Beispiel `225_gtk4_probe.dh`); die Abschnitte bis zur
Abwägung beschreiben ihre Messungen und gelten für das Modul weiter.
Gelaufen unter Windows (GTK 4.24.1 aus dem fertigen Bau von gvsbuild
2026.10.0) und Linux (WSL, GTK 4.14.5 aus Ubuntu 24.04, mit WSLg und über
`xvfb-run`); macOS nicht.

## Ergebnis in Kürze

- **GTK 4 geht als Modul genauso** wie GTK 3: zur Laufzeit geladen, eine
  eigene Tafel der C-Funktionen, Signale mit Kennwort, `GTK4_MAIN` mit
  Rückruf und `GTK4_ITERATE` mit Ereignissen. Rund die Hälfte des Codes des
  Moduls `gtk` war übertragbar (Laden, Handles, Signale, Arten nach GType,
  Rückrufe).
- **Drei Stellen sind grundsätzlich anders:** die Schleife (kein
  `gtk_main`), die Dialoge (warten nicht) und die Menüs (ein Modell mit
  Aktionen). Alle drei sind gebaut und gemessen.
- **Zwei Fallen gefunden und behoben:** neben raylib blieb dessen Fenster
  schwarz, weil GDK 4 seinen OpenGL-Kontext aktuell lässt; und eine
  Glade-Oberfläche mit Signalen lädt GTK 4 gar nicht ohne „Scope“.
- **Unter Windows ist GTK 4 leichter zu bekommen** (ein fertiges ZIP von
  gvsbuild), braucht beim Laufen etwa so viel wie GTK 3 (30 DLLs, 32,6 MB)
  und startet langsamer (670 ms). Es zeichnet dort mit Cairo, nicht mit der
  Grafikkarte.
- **Unter Linux ist GTK 4 seltener schon da** als GTK 3, und die Dialoge der
  Probe brauchen GTK 4.10 (Debian 12 hat 4.8, Ubuntu 22.04 4.6).
- **Empfehlung:** GTK 4 als zweites Modul `gtk4` neben `gtk`, mit
  denselben Befehlsnamen, wo das Verhalten gleich ist, und eigenen, wo es
  sich unterscheidet (Dialoge, Menüs). Für neue Anwendungen unter Windows
  das bessere Modul; für „läuft auf jedem Linux“ bleibt `gtk`.

## Was anders ist als in GTK 3

| | GTK 3 (Modul `gtk`) | GTK 4 (Probe `gtk4`) |
|---|---|---|
| Schleife | `gtk_main`, `gtk_main_iteration_do` | `GMainLoop` (`g_main_loop_run`), `g_main_context_iteration` |
| Fenster zeigen, schließen | `gtk_widget_show_all`, `gtk_widget_destroy`, Signal `delete-event` | `gtk_window_present` (Kinder sind schon sichtbar), `gtk_window_destroy`, Signal `close-request` |
| Kinder | `gtk_box_pack_start` (dehnen, füllen), `gtk_container_add` | `gtk_box_append`, `gtk_window_set_child`; Dehnen je Widget (`hexpand`, `vexpand`); `GtkContainer` gibt es nicht mehr |
| Entfernen | `gtk_widget_destroy` für jedes Widget | nur Fenster zerstören; ein Kind verlässt seinen Behälter (`gtk_box_remove`) |
| Eingabefeld | `gtk_entry_get_text` | `gtk_editable_get_text` (Schnittstelle `GtkEditable`) |
| Kästchen | ein `GtkToggleButton` (also ein Knopf) | `GtkCheckButton` ist **kein** `GtkButton` mehr |
| Klappliste | `GtkComboBoxText` | `GtkDropDown` mit Modell; `GtkComboBoxText` gilt seit 4.10 als veraltet |
| Menüs | Widgets (`GtkMenuItem`), Kürzel über `GtkAccelGroup` | Modell `GMenu`, Aktionen `GSimpleAction` in einer Gruppe am Fenster, Kürzel über `GtkShortcutController` |
| Dialoge | `gtk_dialog_run` wartet | `GtkAlertDialog`, `GtkFileDialog` (ab 4.10) warten nicht, Antwort im Rückruf |
| Glade | `gtk_builder_connect_signals_full` | Signale nur über einen `GtkBuilderScope` |
| Zeichnen | Cairo | GSK: OpenGL, Vulkan oder Cairo |

### Die Schleife

`GTK4_MAIN` legt eine `GMainLoop` an und läuft darin, bis das letzte
gezählte Fenster zerstört ist oder `GTK4_QUIT` kommt; `GTK4_ITERATE`
arbeitet mit `g_main_context_iteration` ab, was ansteht. Für das Programm
ändert sich nichts gegen `gtk`. Neu ist nur: ein Knopf, den GTK 4 per
`gtk_widget_activate` drückt, meldet „clicked“ erst nach einer Viertelsekunde
(er wird sichtbar gedrückt) -- `GTK4_BUTTON_CLICK` löst das Signal darum
selbst aus (`g_signal_emit_by_name`).

### Dialoge ohne Warten

```text
GTK4_MESSAGE(fenster, "Weiter so?", "frage")   kehrt sofort zurueck
...                                            spaeter: Signal "response" mit
                                               Kennwort "frage"
GTK4_RESULT$("frage")                          der gedrueckte Knopf ("" = abgebrochen)
GTK4_DIALOG_CANCEL("frage")                    schliesst ihn (GCancellable)
GTK4_FILE_OPEN(fenster, "Titel", "datei")      ebenso, Antwort ist der Pfad
GTK4_MESSAGE$(fenster, "Text", 800)            nachgebaut wartend, hoechstens 800 ms
```

Gemessen (beide Systeme gleich): die Antwort kommt als Signal, in
`GTK4_MAIN` als Rückruf, beim Pumpen als Ereignis; der Abbruch über
`GCancellable` schließt Meldung und Dateiwahl (unter Windows den Dialog des
Systems) und liefert "". Der wartende Nachbau (`GTK4_MESSAGE$`) dreht
`g_main_context_iteration`, bis die Antwort da ist, und kam nach der Frist
mit "" zurück (8 Zehntel bei 800 ms).

**Folge für Programme:** wer einen Dialog in einem Rückruf von `GTK4_MAIN`
wartend öffnet, hält alle anderen Rückrufe an (sie werden angestellt, bis
der Rückruf endet) -- in GTK 3 war das mit `gtk_dialog_run` genauso. Im
Modul `gtk4` sollten die Dialoge darum standardmäßig nicht warten, und der
wartende Nachbau ist die Ausnahme für kurze Programme.

### Menüs als Modell

`GTK4_MENUBAR` legt für ein Fenster ein `GMenu` an, eine `GtkPopoverMenuBar`
darüber, eine Aktionsgruppe `dh` am Fenster und einen
`GtkShortcutController` (Reichweite global). `GTK4_MENU` hängt ein
Untermenü ins Modell, `GTK4_MENU_ITEM$` eine Aktion (`dh.a0`, `dh.a1` ...),
deren „activate“ das Kennwort meldet, samt Kürzel (`"<Control>n"`). Der
Befehl liefert den Namen der Aktion; `GTK4_ACTION` mit Fenster und Namen löst sie
aus wie der Menüpunkt. Gemessen: die Aktion meldet sich; **die echten
Tastenkürzel sind nicht geprüft** (dafür bräuchte es Tastendrücke von
außen, die diese Probe bewusst nicht schickt).

### Glade-Oberflächen

GTK 4 lädt eine Oberfläche mit `<signal name="clicked" handler="los"/>`
nicht: „No function named `los`“ -- der Builder will für jeden Handler eine
Funktion aus einem Scope. Der fertige C-Scope (`GtkBuilderCScope`) ordnet
Namen festen C-Funktionen zu und gibt dem Rückruf den Namen nicht mit; ein
eigener Scope hieße eine GObject-Klasse anmelden. **Gebaut ist der Umweg:**
das Modul nimmt die `<signal>`-Einträge vor dem Laden heraus, merkt sich
(id des Objekts, Signal, Handler), gibt Objekten ohne id eine, lädt und
verbindet danach selbst -- mit dem Handler als Kennwort wie im Modul `gtk`.
Gemessen: Knöpfe mit und ohne id, `<signal .../>` und `<signal ...></signal>`,
ein unbekanntes Signal wird ein Fehler mit beiden Namen. Nicht abgedeckt:
`object=`- und `swapped=`-Angaben eines Signals (sie werden übergangen).

Die Probe baut für jedes geholte Widget die Oberfläche neu
(`GTK4_BUILDER_WIDGET` mit Text und id) -- im Modul gehört dazu ein Handle für die
Oberfläche wie `GTKBUILDER` in `gtk`.

## Neben raylib: der OpenGL-Kontext

Gemessen mit derselben Bildschleife (grüner Grund, rote Kiste, 120 Bilder)
ohne GTK, mit dem Modul `gtk` und mit `gtk4`, je am Bildschirmfoto von dhrt
(`DHRT_SCREENSHOT`) und an den Punkten auf dem Bildschirm:

| | Mitte | Ecke |
|---|---|---|
| ohne GTK | 192,0,0 (rot) | 0,192,0 (grün) |
| mit GTK 3 | 192,0,0 | 0,192,0 |
| mit GTK 4, ohne Abhilfe | 0,0,0 | 0,0,0 |
| mit GTK 4, mit Abhilfe | 192,0,0 | 0,192,0 |

**Ursache:** GDK 4 legt unter Windows beim Start und beim Zeichnen einen
eigenen OpenGL-Kontext an und lässt ihn aktuell (`epoxy-0.dll` ist geladen),
auch wenn es selbst mit Cairo zeichnet. raylib zeichnet danach im selben
Faden in diesen Kontext, sein Fenster bleibt schwarz. **Abhilfe im Modul:**
eine Wache merkt sich vor jedem Befehl, der GTK arbeiten lässt (Start,
Fenster, Zeigen, Pumpen, Schleife, Dialoge, Freigeben), den aktuellen
Kontext (`wglGetCurrentContext`, `wglGetCurrentDC`) und setzt ihn danach
zurück (`wglMakeCurrent`). Mit `DHRT_GTK4_GL_LASSEN=1` ist sie aus -- so
ist die Gegenprobe gemessen. raylib lief daneben mit 59 Bildern je
Sekunde, die längste Lücke zwischen zwei Bildern lag bei 97 bis 155 ms
(GTK zeichnet in derselben Schleife).

Offen: unter Linux zeichnet GTK 4 mit OpenGL (`GskGLRenderer` über EGL),
raylib/GLFW unter X11 über GLX -- dieselbe Falle ist wahrscheinlich, die
Wache bräuchte dort `eglGetCurrentContext`/`glXGetCurrentContext`. Nicht
gemessen, die Laufzeit in der WSL hat keine Grafik.

## Renderer

| System | Renderer | Bemerkung |
|---|---|---|
| Windows (gvsbuild 4.24.1) | `GskCairoRenderer` | `GSK_RENDERER=gl` scheitert („OpenGL requires Direct Composition“), Vulkan ist nicht eingebaut -- GTK fällt auf Cairo zurück |
| Linux (WSLg, Mesa) | `GskGLRenderer` | Fenster nach 532 ms sichtbar (WSLg), 47 ms unter `xvfb-run` |

`GTK4_RENDERER$` fragt es am Fenster ab. Der Vorteil „GTK 4 zeichnet mit der
Grafikkarte“ gilt unter Windows mit diesem Bau also nicht.

## Verteilung

### Windows

gvsbuild bietet fertige Bauten für GTK 4 **und seit 2026.10.0 auch für
GTK 3** (MSVC, je ein ZIP: GTK 4 299 MB, GTK 3 319 MB; entpackt mit
Debug-Symbolen, Headern und Python 1,1 GB). Davon braucht ein Programm:

- **30 DLLs mit 32,6 MB** (gemessen am laufenden Prozess). Die größten:
  `gtk-4-1.dll` 11,1 MB (GDK steckt mit darin), `harfbuzz-subset.dll`
  4,6 MB, `harfbuzz.dll` 2,7 MB, `gio-2.0-0.dll` 2,4 MB, `fontconfig-1.dll`
  1,9 MB, `epoxy-0.dll` 1,7 MB.
- Sinnbilder `share/icons` 6,9 MB (GTK 4 bringt die nötigsten in sich mit),
  `share/glib-2.0` 0,8 MB, Bildlader 0,1 MB.

Gegen GTK 3 aus Inkscape (45 DLLs, 29,4 MB, MinGW mit `libstdc++`) also
etwa gleich groß. Die DLLs heißen im MSVC-Bau ohne `lib` (`gtk-4-1.dll`),
in MSYS2 mit (`libgtk-4-1.dll`); die Probe nimmt beide. `GTK4_INIT` dauerte
672 ms (GTK 3: 400--425 ms). Auch hier braucht es `SetDllDirectoryW` wie im
Modul `gtk`. Lizenzen wie bei GTK 3 (LGPL-2.1+ für GTK, GLib, Pango,
gdk-pixbuf; dazu graphene MIT, libepoxy MIT, harfbuzz MIT).

**Das macht eine Windows-Laufzeit als Paket deutlich einfacher:** ein
Workflow lädt das ZIP eines festen gvsbuild-Release (Prüfsumme), nimmt die
30 DLLs samt `share`-Teilen und Lizenzen und packt sie als
`gtk4-laufzeit/bin` neben das Modul -- ohne MSYS2 und ohne `ldd`.

### Linux

| System | GTK 4 |
|---|---|
| Ubuntu 24.04 | 4.14 (in der WSL nicht vorinstalliert, `libgtk-4-1` 12 MB) |
| Ubuntu 22.04 | 4.6 -- zu alt für die Dialoge der Probe |
| Debian 12 | 4.8 -- ebenso |

Die Probe lud alle Funktionen beim Start; fehlte eine (GTK vor 4.10), sagte
`GTK4_INIT` „gtk_alert_dialog_new fehlt“. Das Modul lädt die Funktionen ab
4.10 freiwillig und verweigert nur die Dialoge.

### macOS

`brew install gtk4`, nicht ausprobiert; dieselben Fragen wie bei GTK 3
(Hauptfaden, `NSApplication` neben GLFW, Bündeln).

## Was der Schnittstelle fehlt

Dieselben Punkte wie beim Modul `gtk` (FUNCREF halten, Handles als Werte,
verschachtelte Rückrufe; `melden` weckt `WINDOW_WAIT_EVENTS` und die
Beilagen für `--export` sind seit 2026-12-02 gebaut, siehe
[entwurf-modul-gtk.md](entwurf-modul-gtk.md#stufe-2-gebaut-laufzeit)). Die Dialoge ohne Warten machen einen davon
dringlicher: eine Antwort trägt einen Wert, aber ein Ereignis nur zwei
Texte (Art, Daten) und der Rückruf nur, was das Modul ihm gibt -- darum
liegt die Antwort in `GTK4_RESULT$`. Ein Rückruf mit einem dritten Argument
(den Daten des Signals) ginge mit Schnittstelle 2 schon, verlangte aber
von jedem Handler drei Parameter.

Funktionen halten, Handles als Werte und verschachtelte Rückrufe sind seit
2026-12-02 gebaut (Schnittstelle 3, [entwurf-module-3.md](entwurf-module-3.md)):
`GTK4_CONNECT` und `GTK4_TIMEOUT` nehmen auch eine Funktion, die das Signal
mit dem Objekt als Handle ruft. Eine Funktion mitten in einem Befehl
bekommt vorher den OpenGL-Kontext des Programms (die Wachen liegen dafür
auf einem Stapel). Die Antworten der Dialoge bleiben bei `GTK4_RESULT$`.

## Abwägung: GTK 3 oder GTK 4 -- oder beide

| | `gtk` (GTK 3) | `gtk4` |
|---|---|---|
| Linux ohne Nachinstallieren | fast überall | neuere Desktops |
| Windows-Laufzeit beschaffen | MSYS2 oder gvsbuild (seit 2026.10.0 fertig) | gvsbuild fertig |
| Glade-Dateien | direkt | über den Umweg im Modul; Glade selbst kann kein GTK 4, Cambalache schon |
| Dialoge | warten (einfach) | warten nicht (richtiger, aber anders zu schreiben) |
| Zukunft | nur Fehlerbehebungen | wird ausgebaut; WebKitGTK, libadwaita, GtkSourceView 5 nur hier |
| Neben raylib | ohne Weiteres | mit der Wache für den GL-Kontext |

**Vorschlag:** `gtk4` als eigenes Modul neben `gtk`, nicht als Ersatz.

1. **Stufe 1 von `gtk4`:** die Befehle von `gtk` mit Präfix `GTK4_`, wo das
   Verhalten gleich ist (Fenster, Kisten, Raster, Widgets, Text/Wert/
   Auswahl, Eigenschaften, CSS); `GTK4_BUILDER` mit dem Umweg für Signale
   und einem Handle; Menüs als Modell wie in der Probe; Dialoge ohne Warten
   mit `GTK4_RESULT$` und dem wartenden Nachbau mit Frist; die GL-Wache
   unter Windows und Linux; Funktionen ab 4.10 freiwillig. Dazu eine
   Prüfsammlung wie `modul_gtk.dhtest` (Fenster-Fall unter Windows mit
   einem GTK-4-Ordner aus `DHRT_GTK4_PATH`, unter Linux mit `xvfb-run`,
   wenn `libgtk-4-1` da ist).
2. **Windows-Laufzeit für `gtk4`** als Paket aus dem gvsbuild-ZIP (eine
   Entscheidung des Projekts wegen der Lizenzpflichten).
3. Danach gemeinsam für beide: Schnittstelle 3 (Funktionen halten, Handles
   als Werte), `melden` weckt den Leerlauf, Beilagen für `--export` (die
   beiden letzten gebaut 2026-12-02: `gtk4` nennt `gtk4` als Beilage und
   sucht den Ordner auch neben der `paket.json`).

## Stufe 1 gebaut

2026-12-01, 67 Befehle in [`rust/module/gtk4`](../../rust/module/gtk4/README.md),
Beispiele `examples/225_gtk4_modul.dh` (ersetzt die Probe) und
`examples/226_gtk4_notizen.dh` (die Notizen aus 224 für GTK 4), Prüfsammlung
`tests/pruef/werkzeugkette/modul_gtk4.dhtest`, Release-Job `modul_gtk4`.

- **Dieselben Befehle wie `gtk`**, wo das Verhalten gleich ist: Fenster,
  Kisten, Raster, Reiter, Rollbereich, Rahmen, alle Widgets von `gtk`,
  Text/Wert/Haken/Auswahl, Eigenschaften, CSS, `GTK4_BUILDER` mit Handle.
  Wer von `gtk` umsteigt, ändert vor allem das Präfix.
- **Signalnamen aus GTK 3** werden umgesetzt: `delete-event` am Fenster
  → `close-request`, `changed` an der Klappliste → `notify::selected`,
  `changed` am Textbereich → sein Puffer. Das Programm sieht den Namen,
  den es verbunden hat.
- **Menüs:** `GTK4_MENUBAR` nimmt das Fenster (die Leiste gehört zu
  Aktionsgruppe und Kürzeln des Fensters), ein Menüpunkt ist seine
  `GSimpleAction` -- `GTK4_BUTTON_CLICK` löst ihn aus, `GTK4_SET_PROPERTY`
  mit `"enabled"` und FALSE graut ihn aus, `GTK4_SET_TEXT` setzt ihn neu
  ins Modell. `"-"`
  beginnt einen neuen Abschnitt (GTK zeichnet die Linie) und liefert ihn.
- **Dialoge:** `GTK4_MESSAGE` mit Knöpfen (`"Ja|Nein"`), `GTK4_FILE_OPEN`,
  `GTK4_FILE_SAVE` (Filter, Vorschlagsname) ohne Warten; dieselben mit `$`
  warten, mit Frist. ESC gilt als der letzte Knopf. Ein neuer Dialog mit
  einem Kennwort, das noch offen ist, bricht den alten ab; dessen späte
  Antwort zählt nicht mehr.
- **Funktionen ab 4.10 freiwillig:** die Tafel hat einen Teil `frei`; fehlt
  eine, laufen alle anderen Befehle, und der Dialog sagt „braucht GTK 4.10
  oder neuer (hier 4.8.x)“.
- **`GTK4_FREE`:** GTK 4 hat kein `gtk_widget_destroy` -- das Modul nimmt
  ein Kind auf die Art seines Behälters heraus (Kiste, Raster, Seite des
  Reiterwerks, Fenster, Rahmen, Rollbereich samt `GtkViewport`).
- **`GTK4_IMAGE`** zeigt ein `GtkPicture` (in GTK 4 zeigt ein `GtkImage`
  nur Sinnbilder in Sinnbildgröße); ein Bild, das sich nicht laden lässt,
  ist ein Fehler.
- **GL-Wache:** jetzt mit `gdk_gl_context_clear_current` vor dem
  Wiederherstellen (GDK merkt sich seinen aktuellen Kontext und machte ihn
  sonst beim nächsten Zeichnen nicht wieder aktuell) und vor jedem Rückruf
  von `GTK4_MAIN` (der Rückruf darf mit raylib zeichnen). Gemessen unter
  Windows: die Falle zeigt sich, wenn das GTK-Fenster NACH `SCREEN`
  entsteht (ohne Wache „mitte 0 ecke 0“, mit „mitte C00000 ecke C000“ --
  ein Fall der Prüfsammlung). Unter Linux wacht dieselbe Wache über GLX
  und EGL, aber nur, wenn das Programm sie schon geladen hat
  (`RTLD_NOLOAD`); gemessen ist das nicht.
- **Prüfsammlung:** Bau und Signaturen, „ohne GTK“ deutsch und englisch,
  ein Fenster-Fall mit allem (Windows über `DHRT_GTK4_PATH`, Linux über
  `xvfb-run`, wenn `libgtk-4-1` ab 4.10 da ist), die beiden Beispiele mit
  `--probe`, die GL-Wache (nur Windows). Gelaufen unter Windows und in der
  WSL; Gegenproben: Umsetzen von `changed`, Verbinden der Signale aus einer
  Oberfläche, Abbruch über `GCancellable`, Wache aus.

## Offen

- macOS für beide Module.
- Die GL-Wache unter Linux (EGL/GLX) messen -- braucht eine Laufzeit mit
  Grafik unter Linux.
- Echte Tastenkürzel der Menüs (die Probe löst die Aktionen nur aus dem
  Programm aus).
- Ob die Windows-Laufzeit als Paket kommt, und für welches der beiden
  Module (die Beilage ist vorbereitet: ein ZIP mit `gtk4/gtk4/bin/` neben
  der `paket.json`).
