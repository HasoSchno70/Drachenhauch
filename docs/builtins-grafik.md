# Grafik-Built-ins

Grafik, Sound und Eingabe — nativ in der Runtime `dhrt` (raylib). Alle Befehle hier brauchen ein offenes Fenster — also muss vor allem anderen `SCREEN(...)` aufgerufen werden.

Wenn das `camera`-Modul aktiv ist und `CAMERA_SET` aufgerufen wurde, interpretieren alle Drawing-Befehle ihre Koordinaten als **World-Koordinaten** (siehe [Camera-Modul](module-camera.md)).

## Inhalt

- [Fenster und Frame](#fenster-und-frame)
- [Monitore und Fensterposition](#monitore-und-fensterposition)
- [Zeichnen](#zeichnen)
- [Bilder](#bilder)
- [Asset-Preloader (`LOAD_ASSETS`)](#asset-preloader)
- [Sprite-Atlas + Batch-Draw](#sprite-atlas)
- [Z-Layer-Rendering](#z-layer-rendering)
- [Tilemap](#tilemap)
- [Sound und Musik](#sound-und-musik)
- [Eingabe: Tastatur und Maus](#eingabe-tastatur-und-maus)

## Fenster und Frame

| Funktion | Zweck |
|---|---|
| `SCREEN(w, h[, title$[, scale]])` | öffnet Fenster mit logischer Größe `w × h`. `scale > 1` macht jeden logischen Pixel größer (Retro-Look). |
| `FLIP()` | Frame an den Bildschirm ausgeben (synchronisiert auf 60 FPS) |
| `CLS([color])` | Buffer mit `color` füllen (Default: schwarz); im transparenten Fenster (`SCREEN_TRANSPARENT`) zählt das oberste Byte wörtlich als Deckkraft, 0 = durchsichtig -- sonst heißt 0 deckend |
| `SLEEP(ms)` | wartet ms Millisekunden, ohne dass das Fenster einfriert |
| `QUIT_REQUESTED()` → BOOLEAN | TRUE wenn das Programm enden soll: Fenster-X / Alt+F4, das Bildlimit von `DHRT_FRAMES`/`--bilder` — **und per raylib-Default auch `ESC`**, AUSSER in einem Programm mit `gui`: dort gehoert `ESC` ab dem ersten `GUI_UPDATE` den Widgets (Dialog abbrechen, Klappliste schliessen), sonst beendete jedes Abbrechen das ganze Programm. `WINDOW_ESC_QUIT` setzt es ausdruecklich — bisher `QUITREQUESTED` |
| `WINDOW_CLOSE_REQUESTED()` → BOOLEAN | TRUE, wenn der NUTZER das Fenster schliessen will (Kreuz, Alt+F4, die Beenden-Taste) -- ohne das Bildlimit. Das Fenster bleibt dabei offen: ein Programm mit ungesicherter Arbeit fragt erst nach und endet dann selbst. Ein Ereignis, kein Zustand -- es gilt ein Bild lang |
| `WINDOW_SET_RESIZABLE(flag)` | darf der Nutzer das Fenster ziehen? (Vorgabe: nein) — bisher `WINDOW_RESIZABLE` |
| `WINDOW_SET_MIN_SIZE(w, h)` | kleinste Fenstergröße beim Ziehen — bisher `WINDOW_MIN_SIZE` |
| `WINDOW_SET_MAX_SIZE(w, h)` | größte Fenstergröße beim Ziehen — bisher `WINDOW_MAX_SIZE` |
| `WINDOW_MAXIMIZE()` | Fenster auf Bildschirmgröße bringen |
| `WINDOW_MINIMIZE()` | Fenster in die Leiste legen |
| `WINDOW_RESTORE()` | aus maximiert oder minimiert zurückholen |
| `WINDOW_RESIZED()` → BOOLEAN | hat das Fenster seit dem letzten Bild seine Größe geändert? |
| `SCROLL(dx, dy)` | verschiebt nichts -- jedes Bild wird neu gezeichnet; ein Fehler mit dem Hinweis auf `CAMERA_SET` und Render-Ziele |
| `LOAD_ASSETS(manifest_path)` → INTEGER | Bilder und Klänge aus einem JSON-Manifest vorab laden (siehe Asset-Preloader) |
| `IMAGE_CONVOLVE(image, kernel)` → IMAGE | Faltung mit einem quadratischen Kern (3×3, 5×5 …, `ARRAY OF FLOAT`) -- ein neues Bild |
| `WINDOW_SET_TITLE(title$)` | Fenstertitel im Lauf ändern — etwa für den Dateinamen oder den Punktestand — bisher `SETWINDOWTITLE` |
| `WINDOW_SET_FULLSCREEN(fs)` | Vollbild ein- oder ausschalten — bisher `SET_FULLSCREEN` |
| `WINDOW_IS_FULLSCREEN()` → BOOLEAN | läuft es gerade im Vollbild? |
| `WINDOW_FOCUSED()` → BOOLEAN | ist das Fenster im Vordergrund? — damit pausiert man, wenn der Nutzer wegklickt |
| `WINDOW_MINIMIZED()` / `WINDOW_MAXIMIZED()` / `WINDOW_HIDDEN()` → BOOLEAN | Zustand des Fensters abfragen |
| `WINDOW_FOCUS()` | das eigene Fenster nach vorne holen |
| `WINDOW_HIDE()` / `WINDOW_SHOW()` | das Fenster verschwinden lassen, auch aus der Taskleiste, und zurückholen — für Werkzeuge, die im Tray leben |
| `TRAY_SHOW([image[, hint$]])` | ein Symbol im Infobereich zeigen — unter Windows in der Taskleiste, unter macOS in der Menüleiste, unter Linux in der Leiste des Desktops (über D-Bus); ohne Bild das aus `WINDOW_ICON`, sonst das Standardsymbol; der Hinweis erscheint beim Darüberfahren (Vorgabe: der Fenstertitel) |
| `TRAY_HIDE()` / `TRAY_SHOWN()` → BOOLEAN | das Symbol entfernen; steht es gerade da? Beim Programmende verschwindet es von selbst |
| `TRAY_SET_TOOLTIP(hint$)` | den Hinweis ändern (etwa einen Fortschritt) — bisher `TRAY_TOOLTIP` |
| `TRAY_SET_MENU(entries$)` | das Menü der rechten Maustaste (macOS auch Ctrl+Klick); die Einträge stehen durch senkrechte Striche getrennt in einem Text, ein einzelnes `-` ist ein Trenner, höchstens 64 Einträge — bisher `TRAY_MENU` |
| `TRAY_CLICKED()` / `TRAY_DOUBLE_CLICKED()` → BOOLEAN | wurde das Symbol in diesem Bild angeklickt? Gilt genau ein Bild, wie `GUI_CLICKED`; einen Doppelklick meldet Linux nicht |
| `TRAY_MENU_CLICKED$()` → STRING | der Text des Menüeintrags, der in diesem Bild gewählt wurde, sonst `""` |
| `NOTIFY(title$[, text$])` | eine Mitteilung des Systems — unter Windows am Tray-Symbol (ohne Symbol legt sie eins an), unter macOS über `osascript`, unter Linux über `notify-send` |
| `NOTIFY_CLICKED()` → BOOLEAN | wurde die Mitteilung in diesem Bild angeklickt? (Windows) |
| `WINDOW_DPI_X()` / `WINDOW_DPI_Y()` → FLOAT | Bildschirm-Skalierung (1.0 normal, 2.0 HiDPI) — ohne sie weiß ein Programm nicht, ob seine Pixelgrößen auf dem Zielgerät winzig herauskommen |
| `WINDOW_RENDER_WIDTH()` / `WINDOW_RENDER_HEIGHT()` → INTEGER | die echte Pixelgröße des Fensters — auf einem HiDPI-Schirm größer als `SCREENWIDTH()`/`SCREENHEIGHT()` |
| `WINDOW_WAIT_EVENTS([seconds])` | `FLIP` wartet auf eine Eingabe, höchstens so lange — ein Werkzeug, das nur auf Klicks reagiert, braucht dann kaum Rechenzeit; `0` schaltet ab, ohne Argument: die eingestellte Dauer. Nach einer Eingabe läuft es 0,35 s ohne Warten nach, bei gedrückter Maustaste auch; die gui kürzt die Frist auf ihr nächstes Bild (Schreibmarke, Hilfetext, Animation, Toast — `GUI_NEXT_FRAME`); ein Ereignis eines eigenen Moduls (`MODULE_EVENT_NEXT`) weckt es, ebenso ein fertiger Auftrag im Hintergrund (`HTTP_*_START`, `TASK_START` …); mit fester Bildzahl (`DHRT_FRAMES`) wartet es nie |
| `WINDOW_SET_WAIT_EVENTS(ms)` | dasselbe mit der Frist in ms (Regel 9) |
| `WINDOW_GET_WAIT_EVENTS()` → FLOAT | die eingestellte Frist in ms |
| `WINDOW_IDLE_WAIT()` → FLOAT | wie lange das letzte `FLIP` höchstens warten durfte (Sekunden, 0 = gar nicht) |
| `FPS()` → INTEGER | gemessene Bilder je Sekunde |
| `DRAW_FPS(x, y[, color])` | die Bildrate als „60 FPS“ in der eingebauten Schrift zeigen, in Bildschirmkoordinaten (die Kamera gilt nicht); ohne Farbe grün, unter 30 orange, unter 15 rot — bisher `DRAWFPS` |
| `WINDOW_SET_FPS(n)` | Ziel-Bildrate; `0` = so schnell wie möglich — bisher `SETFPS` |
| `FILES_DROPPED()` → INTEGER | wie viele Dateien wurden in diesem Bild ins Fenster gezogen oder (macOS) vom Finder übergeben? Gilt genau ein Bild, beliebig oft abfragbar |
| `FILE_DROPPED(i)` → STRING | Pfad der `i`-ten davon |
| `CLIPBOARD_GET()` → STRING | Text aus der Zwischenablage lesen; leer, wenn sie gerade ein anderes Programm hält |
| `CLIPBOARD_SET(text$)` | Text in die Zwischenablage legen — **Fehler**, wenn das nicht gelingt |
| `CLIPBOARD_SET_IMAGE(image)` | ein `IMAGE` in die Zwischenablage legen (andere Programme fügen es als Bild ein) — **Fehler**, wenn das nicht gelingt |
| `CLIPBOARD_GET_IMAGE()` → INTEGER | das Bild aus der Zwischenablage als neues `IMAGE`; `-1`, wenn keines darin ist |
| `CLIPBOARD_HAS_IMAGE()` → BOOLEAN | liegt gerade ein Bild darin? |
| `CLIPBOARD_SET_FILES(paths)` | Dateien (`ARRAY OF STRING`, relativ oder absolut) in die Zwischenablage legen — „Einfügen“ im Explorer/Finder kopiert sie |
| `CLIPBOARD_GET_FILES()` → ARRAY OF STRING | Dateien aus der Zwischenablage (leer, wenn keine darin sind) |
| `DRAG_OUT_FILES(paths)` → STRING | Dateien aus dem Fenster **hinausziehen** (auf den Desktop, in ein Mail-Programm …); liefert `"copy"`, `"move"`, `"link"` oder `""` (englisch, Regel 14) |
| `DRAG_OUT_TEXT(text$)` → STRING | Text hinausziehen (in einen Editor, ein Textfeld) — wie `DRAG_OUT_FILES` |
| `GFX_PUSH()` | Zeichenzustand sichern: Kamera, Ebenen, Licht, Umgebung, Schatten, 3D-Kamera, Schrift, `POSTFX` |
| `GFX_POP()` | ihn zurückholen — **ohne vorheriges `PUSH` ein Fehler** |
| `GFX_DEPTH()` → INTEGER | wie tief ist der Stapel? |

### Das Tray-Symbol unter macOS und Linux

Die `TRAY_*`-Befehle verhalten sich auf allen drei Systemen gleich; was das
System dazu beiträgt, unterscheidet sich:

* **macOS:** das Symbol steht in der Menüleiste, auf 18 Punkte gebracht. Ein
  Klick ist `TRAY_CLICKED`, zwei schnell hintereinander zusätzlich
  `TRAY_DOUBLE_CLICKED`; die rechte Taste oder Ctrl+Klick öffnen das Menü.
* **Linux:** das Symbol meldet sich über D-Bus bei der Leiste an (das
  Verfahren *StatusNotifierItem* von KDE, samt Menü). KDE Plasma, Xfce,
  LXQt und Cinnamon zeigen es; **GNOME nur mit der Erweiterung
  „AppIndicator“**. Ohne Leiste bleibt das Symbol unsichtbar, `TRAY_SHOW` ist
  aber kein Fehler — startet die Leiste später, meldet es sich von selbst
  an. Ohne D-Bus-Sitzung (etwa über SSH) ist `TRAY_SHOW` ein Fehler.
  Einen Doppelklick kennt das Verfahren nicht.
* **Mitteilungen** (`NOTIFY`) gehen unter macOS über `osascript`, unter
  Linux über `notify-send`; einen Klick darauf meldet dort keins von beiden.
* `dhrt pruef tray` lässt das Symbol des Systems einmal echt durchlaufen —
  anlegen, zurücklesen, Klick und Menüwahl — und sagt, was dabei herauskam.

Ein ganzes Werkzeug, das im Infobereich lebt, zeigt
`examples/209_pausenwecker.dh`: Menü, Hinweis, der herunterzählt,
Mitteilung, und das Kreuz versteckt das Fenster nur.

### Die Zwischenablage gehört jeweils einem Programm

Unter Windows kann immer nur **ein** Prozess die Zwischenablage offen haben.
Wer sie in dem Moment braucht, wird abgewiesen — und das passiert im Alltag
laufend: ein Passwortmanager, ein Zwischenablage-Verlauf, ein zweites
Programm, das gerade kopiert.

`CLIPBOARD_SET` wartet deshalb ab und versucht es erneut (gemessen bis rund
**700 ms** Blockade; danach gibt es nach 711 ms auf). Gelingt es trotzdem
nicht, ist das ein **Laufzeitfehler** — kein Schweigen. Der Grund dafür ist
unangenehm konkret: schlägt das Schreiben still fehl, steht beim nächsten
Einfügen der **alte** Inhalt da, und der Schaden zeigt sich irgendwo ganz
anders. Wer das abfangen will, nimmt `TRY ... CATCH`.

`CLIPBOARD_GET` liefert in dem Fall einen **leeren Text**. Bis 2026-09-20
stürzte es dort ab (Speicherzugriffsverletzung) — GLFW gibt einen Null-Zeiger
zurück, auf den ungeprüft zugegriffen wurde. Das traf jedes Programm mit
Strg+C/V, nicht nur Tests.

```basic
TRY
    CLIPBOARD_SET(text$)
CATCH e
    TEXT(10, 10, "Kopieren ging gerade nicht")
END TRY
```

### Bilder und Dateien, Ziehen hinaus

Text geht über GLFW; **Bilder und Dateilisten** über die Zwischenablage des
Systems (Windows, macOS, Linux mit X11 -- unter Wayland über XWayland).
`CLIPBOARD_GET_IMAGE` legt ein neues `IMAGE` an, das man wie jedes andere
zeichnet, bearbeitet oder mit `IMAGE_FREE` wieder freigibt.

**Ziehen hinaus** (`DRAG_OUT_FILES`, `DRAG_OUT_TEXT`) übergibt den Zug dem
System: der Befehl kehrt erst zurück, wenn abgelegt oder abgebrochen ist
(ESC), und nennt, was das Ziel getan hat. Er beginnt **nur, solange die
linke Maustaste gedrückt ist** -- ohne Taste legte das System sofort dort
ab, wo der Zeiger steht; dann liefert er sofort `""`. Gedacht ist er für den
Moment, in dem ein gui-Zug (`GUI_DRAGGING()`) das Fenster verlässt:

```basic
IMPORT "gui"
IF GUI_DRAGGING() AND (MOUSEX() < 0 OR MOUSEY() < 0 OR MOUSEX() >= SCREENWIDTH() OR MOUSEY() >= SCREENHEIGHT()) THEN
    PRINT DRAG_OUT_FILES(["bericht.pdf"])
END IF
```

Ziehen hinaus gibt es bisher **nur unter Windows** (über die Shell, wie der
Explorer selbst); unter macOS und Linux liefert es `""`. Mit
`DHRT_CLIPBOARD=privat` (jedes Programm unter `dhrt test`) bleiben auch
Bilder und Dateilisten im Prozess.

Klassischer Game-Loop:

```basic
SCREEN(320, 240, "Mein Spiel", 2)

WHILE NOT QUITREQUESTED()
    CLS(RGB(20, 20, 30))

    ' ... zeichnen ...

    FLIP()
    SLEEP(16)
WEND
```

`scale=2` öffnet ein 640×480-Fenster, in dem aber alle Koordinaten weiterhin in 320×240 logischer Auflösung gerechnet werden — die Pixel werden hochskaliert.

## Monitore und Fensterposition

Display-Infos und das Platzieren des Programmfensters auf dem Desktop. Monitor-Index läuft von `0` bis `MONITOR_COUNT()-1`. Alle Maße hier sind **echte OS-Pixel** (kein `scale`), weil sie die Hardware bzw. die Lage auf dem Desktop beschreiben — nicht das logische `SCREEN`-Raster.

| Funktion | Zweck |
|---|---|
| `MONITOR_COUNT()` → INTEGER | Anzahl angeschlossener Monitore |
| `CURRENT_MONITOR()` → INTEGER | Index des Monitors, auf dem das Fenster gerade überwiegend liegt |
| `MONITOR_WIDTH(i)` → INTEGER | native Breite von Monitor `i` (px) |
| `MONITOR_PHYSICAL_WIDTH(i)` / `MONITOR_PHYSICAL_HEIGHT(i)` → INTEGER | Größe von Monitor `i` in Millimetern, wie er sie meldet (0, wenn nicht) — mit `MONITOR_WIDTH` die echte Punktdichte |
| `MONITOR_HEIGHT(i)` → INTEGER | native Höhe von Monitor `i` (px) |
| `MONITOR_REFRESH(i)` → INTEGER | Bildwiederholrate von Monitor `i` (Hz) |
| `MONITOR_NAME(i)` → STRING | Anzeigename von Monitor `i` |
| `MONITOR_X(i)`, `MONITOR_Y(i)` → INTEGER | Position von Monitor `i` im virtuellen Desktop (px) |
| `WINDOW_SET_MONITOR(i)` | Fenster auf Monitor `i` schieben (ungültiger Index wird ignoriert) — bisher `SET_WINDOW_MONITOR` |
| `WINDOW_X()`, `WINDOW_Y()` → INTEGER | Position der linken oberen Fensterecke (px) |
| `WINDOW_SET_POS(x, y)` | Fenster an die OS-Pixelposition `(x, y)` setzen — bisher `SET_WINDOW_POS` |

### Echtes natives Vollbild

| Funktion | Zweck |
|---|---|
| `SCREEN_NATIVE([title$])` | Vollbild in der **echten Auflösung** des aktuellen Monitors |

`SCREEN_NATIVE()` ist der direkte Weg zu scharfem Vollbild und ersetzt `SCREEN(...)`:

```basic
SCREEN_NATIVE("Mein Spiel")
' SCREENWIDTH()/SCREENHEIGHT() liefern jetzt die Monitor-Auflösung
```

Der Unterschied zur Zusammensetzung aus `SCREEN(w, h)` **+** `SET_FULLSCREEN(TRUE)`: bei letzterem wird ein kleines Backbuffer (z. B. 1280×720) auf den Monitor **hochskaliert** → unscharf. `SCREEN_NATIVE()` rendert dagegen 1:1 in nativen Pixeln (logisches Raster = Monitor-Auflösung). Wer die logische Auflösung selbst festlegen will, nutzt weiterhin die manuelle Variante:

```basic
DIM m AS INTEGER : m = CURRENT_MONITOR()
SCREEN(MONITOR_WIDTH(m), MONITOR_HEIGHT(m), "Vollbild", 1)
SET_FULLSCREEN(TRUE)
```

Komplettes Beispiel mit allen Monitoren, Live-Fensterposition und Monitor-Wechsel: [`examples/120_monitors.dh`](../examples/120_monitors.dh).

### Transparente Fenster & Desktop-Overlay

Der Fenster-Hintergrund kann durchscheinen, sodass der Desktop sichtbar bleibt — für schwebende Overlays (Visualizer, HUD, Effekt) oder Fenster mit „Glas"-Hintergrund.

| Funktion | Zweck |
|---|---|
| `SCREEN_TRANSPARENT(w, h[, title$[, scale]])` | öffnet ein Fenster mit **transparentem** Hintergrund; `w`/`h` = 0 → ganzer aktueller Monitor (Vollbild-Overlay) |
| `WINDOW_SET_UNDECORATED(flag)` | Fensterrahmen/Titelleiste aus (`TRUE`) / ein (`FALSE`) — bisher `WINDOW_UNDECORATED` |
| `WINDOW_SET_TOPMOST(flag)` | Fenster immer im Vordergrund halten — bisher `WINDOW_TOPMOST` |
| `WINDOW_ESC_QUIT(on)` | `ESC` als Fenster-Schliessen-Taste an/aus (raylib-Default: **an**, mit `gui` ab dem ersten `GUI_UPDATE` **aus**). Mit `FALSE` ist `ESC` eine ganz normale Taste (`QUITREQUESTED` wird dann nur noch durch Fenster-X / Alt+F4 ausgelöst) — für Spiele, die `ESC` fürs Pause-/Hauptmenü nutzen. Ein ausdrueckliches `WINDOW_ESC_QUIT(TRUE)` gilt auch mit `gui` |
| `WINDOW_PASSTHROUGH(flag)` | Maus-Klicks zum Desktop **durchreichen** (klick-durchlässiges Widget) |

**Wichtig:** `SCREEN_TRANSPARENT(...)` muss die **allererste** Grafik-Anweisung sein (vor `LOADIMAGE`/`SCREEN`/…). Transparenz ist ein Fenster-Erzeugungs-Flag und lässt sich nicht nachträglich setzen. `WINDOW_UNDECORATED`/`WINDOW_TOPMOST`/`WINDOW_PASSTHROUGH` dagegen jederzeit. `WINDOW_PASSTHROUGH(TRUE)` braucht ein randloses Fenster (`WINDOW_UNDECORATED(TRUE)`); die Tastatur (z. B. `ESC`) erreicht das Fenster dann nur, solange es den Fokus hat — nach einem Desktop-Klick zum Beenden Stop-Knopf im Editor bzw. `Alt+F4`.

Im Transparent-Modus nimmt `CLS` das **Alpha-Byte wörtlich**:

```basic
CLS()              ' voll durchsichtig -> der Desktop scheint ueberall durch
CLS(&HC0101826)    ' halbtransparenter Hintergrund (Alpha 0xC0) -> Desktop schimmert gedimmt durch
```

(Im normalen, nicht-transparenten Modus bleibt der Hintergrund wie gehabt immer deckend.)

**Desktop-Overlay** (randlos, immer oben, voll durchsichtig):

```basic
SCREEN_TRANSPARENT(420, 420, "Overlay")
WINDOW_UNDECORATED(TRUE)
WINDOW_TOPMOST(TRUE)
WHILE NOT QUITREQUESTED()
    CLS()                       ' nur das Gezeichnete ist sichtbar
    CIRCLE(210, 210, 100, RGB(60, 200, 255))
    FLIP()
WEND
```

Beispiele: [`examples/123_overlay.dh`](../examples/123_overlay.dh) (Overlay), [`examples/124_glass_window.dh`](../examples/124_glass_window.dh) (Glas-Fenster), [`examples/125_vortex_overlay.dh`](../examples/125_vortex_overlay.dh) (Wirbel-Overlay), [`examples/126_audio_overlay.dh`](../examples/126_audio_overlay.dh) (klick-durchlässiger Musik-Visualizer via `AUDIO_FFT`).

> Hinweis: Transparenz wirkt im direkten Render-Pfad. Mit aktivem Post-Processing-Shader (`POSTFX`) wird der Bildschirm deckend präsentiert.

## Native Datei-Dialoge

Echte Windows-Dialoge zum Auswählen von Dateien/Ordnern. Alle drei sind **blockierend** (modaler Systemdialog) und geben den gewählten Pfad als STRING zurück — bei Abbruch einen **leeren String**. `endungen$` ist eine kommagetrennte Liste von Dateiendungen ohne Punkt (z. B. `"png,jpg,gb"`).

| Funktion | Zweck |
|---|---|
| `FILE_OPEN_DIALOG([title$[, extensions$]])` → STRING | Datei zum Öffnen wählen |
| `FILE_SAVE_DIALOG([title$[, default$[, extensions$]]])` → STRING | Datei zum Speichern wählen (`default$` = vorgeschlagener Dateiname, erst das dritte Argument sind die Endungen -- `--check` warnt, wenn an zweiter Stelle nur eine Endung steht) |
| `FOLDER_DIALOG([title$])` → STRING | Ordner wählen |

```basic
DIM pfad AS STRING
pfad = FILE_OPEN_DIALOG("Bild laden", "png,jpg")
IF pfad <> "" THEN
    DIM bild AS IMAGE : bild = LOADIMAGE(pfad)
    ' ...
END IF
```

Komplettes Beispiel: [`examples/127_filedialog.dh`](../examples/127_filedialog.dh).

## Zeichnen

Farbe wird als 24-Bit-INTEGER (`&HRRGGBB`) angegeben, am einfachsten via `RGB(r, g, b)` oder über die [Farb-Konstanten](sprache.md#built-in-konstanten) (`RED`, `GREEN`, …).

| Funktion | Zweck |
|---|---|
| `PLOT(x, y[, color])` | einzelnes Pixel |
| `LINE(x1, y1, x2, y2[, color])` | Linie (1px) |
| `LINEW(x1, y1, x2, y2, width[, color])` | Linie mit Strichbreite (Float) |
| `BOX(x1, y1, x2, y2[, color])` | gefülltes Rechteck |
| `RECT(x1, y1, x2, y2[, color])` | Rechteck-Rahmen (1px) |
| `BOX_ROUND(x1, y1, x2, y2, radius[, color])` | gefülltes Rechteck mit runden Ecken — bisher `BOXROUND` |
| `RECT_ROUND(x1, y1, x2, y2, radius[, color])` | Rechteck-Rahmen mit runden Ecken — bisher `RECTROUND` |
| `DRAW_GRADIENT_V(x1, y1, x2, y2, color1, color2)` | Rechteck mit **vertikalem** Farbverlauf (oben→unten) — bisher `GRADIENTV` |
| `DRAW_GRADIENT_H(x1, y1, x2, y2, color1, color2)` | Rechteck mit **horizontalem** Farbverlauf (links→rechts) — bisher `GRADIENTH` |
| `GRADIENT4(x1, y1, x2, y2, top_left, top_right, bottom_right, bottom_left)` | Rechteck mit je einer Farbe in jeder Ecke, im Uhrzeigersinn ab oben links; dazwischen wird gemischt |
| `DRAW_BOX_ROT(x, y, width, height, angle_deg[, color])` | gefülltes Rechteck **zentriert** auf (x, y), um seine Mitte gedreht (Grad, im Uhrzeigersinn wie `DRAWIMAGEROT`) — bisher `BOXROT` |
| `CIRCLE(x, y, r[, color])` | gefüllter Kreis |
| `CIRCLE_OUTLINE(x, y, r[, color])` | Kreis nur als Kontur (Gegenstück zu `CIRCLE`) — bisher `CIRCLEOUTLINE` |
| `CIRCLE_GRADIENT(x, y, r, inner, outer)` | Kreis mit Verlauf von der Mitte (`inner`) zum Rand (`outer`); mit `RGBA` als Randfarbe ein weicher Schein |
| `PIE(x, y, r, from_deg, to_deg[, color])` | gefülltes Kreisstück (Tortenstück); Winkel in **Grad**, 0 = rechts, im Uhrzeigersinn |
| `PIE_OUTLINE(x, y, r, from_deg, to_deg[, color])` | Kreisstück nur als Kontur, mit beiden Radien — bisher `PIEOUTLINE` |
| `NGON(x, y, corners, r, angle_deg[, color])` | gefülltes regelmäßiges Vieleck (3..1000 Ecken) um (x, y), Radius bis zu den Ecken, um `angle_deg` Grad gedreht |
| `NGON_OUTLINE(x, y, corners, r, angle_deg[, color[, width]])` | regelmäßiges Vieleck nur als Kontur; `width` wie bei `LINEW` — bisher `NGONOUTLINE` |
| `DRAW_LINE_DASHED(x1, y1, x2, y2, dash, gap[, color])` | gestrichelte Linie, Strich- und Lückenlänge in Punkten — bisher `LINEDASHED` |
| `SPLINE(xs, ys[, color[, width]])` | weiche Catmull-Rom-Kurve durch die Punkte; `xs`/`ys` sind `ARRAY OF INTEGER` gleicher Länge |
| `SPLINE_BASIS(xs, ys[, color[, width]])` | B-Spline: noch weicher als `SPLINE`, läuft aber **nicht** durch die Punkte, sondern wird von ihnen gezogen (mindestens 4) |
| `SPLINE_BEZIER(xs, ys[, color[, width]])` | Kette kubischer Bézierkurven: Anfang, dann je zwei Kontrollpunkte und ein Ende (4, 7, 10 … Punkte) — so wie Zeichenprogramme Pfade speichern |
| `BEZIER(x1, y1, kx, ky, x2, y2[, color[, width]])` | quadratische Bézierkurve von (x1, y1) nach (x2, y2), zum Kontrollpunkt (kx, ky) hin gebogen |
| `BEZIER3(x1, y1, k1x, k1y, k2x, k2y, x2, y2[, color[, width]])` | kubische Bézierkurve mit zwei Kontrollpunkten (S-Kurven, Verbindungslinien zwischen Knoten) |
| `TRIANGLE(x1, y1, x2, y2, x3, y3[, color])` | gefülltes Dreieck |
| `TRIANGLE_OUTLINE(x1, y1, x2, y2, x3, y3[, color[, width]])` | Dreieck nur als Kontur — bisher `TRIANGLEOUTLINE` |
| `POLYGON(points[, color])` | gefülltes Polygon — `points` ist ein Feld `[x1, y1, x2, y2, …]` oder eine Liste von Punkten `[(x1, y1), (x2, y2), …]` (auch VEC2), mindestens 3 Punkte; Kommazahlen verlieren wie bei jedem Zeichenbefehl ihre Nachkommastellen |
| `POLYGON_OUTLINE(points[, color[, width]])` | Polygon nur als Kontur, `points` wie bei `POLYGON` — bisher `POLYGONOUTLINE` |
| `ELLIPSE(x1, y1, x2, y2[, color])` | gefüllte Ellipse, eingepasst in die Bounding-Box |
| `ELLIPSE_OUTLINE(x1, y1, x2, y2[, color[, width]])` | Ellipse nur als Kontur — bisher `ELLIPSEOUTLINE` |
| `ARC(x1, y1, x2, y2, start_rad, end_rad[, color[, width]])` | Bogen-Segment in der Bounding-Box; Winkel in Radiant, gegen den Uhrzeigersinn. `width` (Float, optional) = Strichbreite; ohne Angabe 1px (zoom-unabhaengig), mit Angabe wie `LINEW`/`SPLINE` mit `CAMERA_SET`-Zoom skaliert |
| `ARC_DEG(x1, y1, x2, y2, from_deg, to_deg[, color[, width]])` | derselbe Bogen in **Grad**, 0 = rechts, im Uhrzeigersinn -- wie `PIE` |
| `TEXT(x, y, s$[, color])` | Text bei (x, y) |
| `DRAW_TEXT_ROT(x, y, s$, angle_deg[, scale[, color]])` | Text **zentriert** auf (x, y), um das Zentrum gedreht (Grad, wie `DRAWIMAGEROT`) und skaliert — für Score-Popups, schräge Labels. Nutzt aktiven Font/Größe — bisher `TEXTROT` |

> **Eckpunkt-Reihenfolge egal:** gefülltes `TRIANGLE` und `POLYGON` zeichnen
> unabhängig von der Wicklung — ob die Punkte im oder gegen den Uhrzeigersinn
> angegeben sind, die Fläche erscheint immer (dhrt dreht intern bei Bedarf um).

```basic
SCREEN(320, 240, "Zeichnen-Demo", 2)

CLS(RGB(20, 20, 30))

PLOT(100, 50, RGB(255, 255, 255))
LINE(0, 0, 319, 239, RGB(255, 0, 0))
BOX(50, 50, 150, 100, RGB(0, 200, 0))     ' gefuellt
RECT(50, 110, 150, 160, RGB(0, 200, 0))   ' Rahmen
CIRCLE(200, 80, 30, RGB(255, 200, 0))
TRIANGLE(20, 200, 60, 200, 40, 230, RGB(255, 100, 255))

' Polygon mit Punkt-Array
DIM pent[10] AS INTEGER
pent[0] = 100 : pent[1] = 200 : pent[2] = 140 : pent[3] = 175
pent[4] = 180 : pent[5] = 200 : pent[6] = 165 : pent[7] = 245
pent[8] = 115 : pent[9] = 245
POLYGON(pent, RGB(0, 200, 200))

ELLIPSE(220, 180, 290, 230, RGB(0, 0, 255))
ARC(180, 180, 280, 280, 0.0, 3.14, RGB(255, 255, 0), 2)
TEXT(10, 200, "Hallo", RGB(255, 255, 255))

FLIP()
SLEEP(2000)
```

**Hinweis zu BOX/RECT:** beide nehmen `(x1, y1, x2, y2)` als Eckpunkte (inklusive). `BOX(0, 0, 9, 9)` zeichnet 10×10 Pixel.

## Transparenz und Blend-Modi

Farben können einen **Alpha-Kanal** tragen (`&Haarrggbb`, oberstes Byte = Deckkraft):

| Funktion | Zweck |
|---|---|
| `RGBA(r, g, b, a)` → INTEGER | Farbe mit Alpha (`a` 0..255, 255 = voll deckend) |
| `ALPHA(color)` → INTEGER | Alpha-Kanal (0..255) aus einer Farbe lesen |
| `BLEND_SET_MODE(name$)` | Mischmodus für folgende Draws: `"alpha"` (Standard), `"add"` (additiv – Glow/Licht), `"mult"` (multiplikativ – Schatten/Tönung), `"subtract"` (Hintergrund minus Farbe, mal deren Deckkraft – die Deckkraft des Hintergrunds bleibt) — bisher `BLEND_MODE` |

`BLEND_MODE` gilt bis zum nächsten Aufruf — nach einem Effekt mit `BLEND_MODE("alpha")` zurückstellen.

```basic
' Glühende Funken: additiv überlagern -> helle Überlappungen
BLEND_MODE("add")
FOR i = 0 TO 20
    CIRCLE(RND(320), RND(240), 8, RGBA(255, 180, 60, 120))
NEXT
BLEND_MODE("alpha")          ' zurück zum Normal-Modus
```

## Clip-Rechteck (Scissor)

| Funktion | Wirkung |
|---|---|
| `SCISSOR(x, y, width, height)` | Folgende Draws werden auf dieses Rechteck beschnitten |
| `SCISSOR_END()` | Die oberste Beschränkung zurücknehmen |
| `SCISSOR_DEPTH()` → INTEGER | Wie viele Clips gerade offen sind |

Das ist ein **Stapel**: ein inneres `SCISSOR` wird mit dem äußeren
*geschnitten*, es ersetzt es nicht. Die Koordinaten sind Welt-Koordinaten
und folgen der Kamera wie jeder andere Draw.

```basic
' Eine scrollbare Liste: nur der Ausschnitt ist zu sehen
SCISSOR(20, 40, 200, 120)
FOR i = 0 TO 30
    TEXT(24, 44 + i * 20 - versatz, "Zeile " + STR$(i))
NEXT
SCISSOR_END()
```

Ein `SCISSOR_END()` ohne offenes `SCISSOR` ist ein **Fehler** — es nähme
sonst dem umgebenden Code (etwa einem `gui`-Fenster) seine Beschränkung weg,
und das fiele erst als Zeichnen über den Rand hinaus auf. Ein vergessenes
`SCISSOR_END()` wirkt dagegen nur bis zum Bildende.

Ohne diesen Befehl blieb für einen begrenzten Zeichenbereich nur der Umweg
über ein Render-Target (`RENDERTARGET_NEW`/`BEGIN`/`END`/`DRAW`) — also eine
zweite Zeichenfläche samt Speicher, wo ein Rechteck genügt.

## Schrift

| Funktion | Wirkung |
|---|---|
| `TEXT(x, y, s$[, color])` | Text bei (x, y) in der aktiven Schrift |
| `TEXT_SET_SIZE(size)` | Schriftgröße für folgende `TEXT`-Aufrufe (4–400) — bisher `TEXT_SIZE` |
| `TEXT_WIDTH(s$)` | Pixelbreite von `s$` in der aktiven Schrift/Größe |
| `TEXT_HEIGHT()` | Zeilenhöhe der aktiven Schrift |
| `TEXT_SET_STYLE(style$)` | Stil für folgende `TEXT`-Aufrufe: `fett`, `kursiv`, `unterstrichen`, `durchgestrichen`, verbunden mit `+` (`"fett+unterstrichen"`); `"normal"` schaltet zurück — bisher `TEXT_STYLE` |
| `TEXT_GET_STYLE$()` | der gesetzte Stil als Text, englisch, z. B. `"bold+italic"` |
| `TEXT_BOLD(on)` / `TEXT_ITALIC(on)` | nur Fett bzw. Kursiv an- oder ausschalten, der Rest des Stils bleibt |
| `FONT_STYLE(font, style$)` → FONT | der echte fette/kursive Schnitt einer geladenen Schrift (sucht die Datei daneben, z. B. `segoeuib.ttf` zu `segoeui.ttf`); gibt es keinen, kommt `font` selbst zurück |
| `FONT_HAS_STYLE(font, style$)` | TRUE, wenn es diesen Schnitt als Datei gibt -- sonst bildet die Laufzeit ihn nach |
| `FONT_LOAD(path$, size[, chars$])` → FONT | TTF/OTF/TTC laden → FONT-Handle (INTEGER); `chars$` = Schriftblöcke (`"kyrillisch, griechisch"`, `"japanisch"`, `"emoji"` …) oder die Zeichen selbst, die gebacken werden sollen. Statt eines Pfads geht auch eine **eingebaute Schrift**: `"sans"`, `"serif"`, `"mono"` (DejaVu, je mit `-fett`, `-kursiv`, `-fett-kursiv`) und `"noten"` (Noto Music: Schlüssel, Notenköpfe, Pausen, Vorzeichen aus dem Block „Musical Symbols“, SIL OFL). Ein Zeichen, das nicht gebacken wurde, holt das nächste Bild aus derselben Datei nach — bisher `LOADFONT` |
| `FONT_FREE(font)` | die Schrift samt ihren Schnitten (`FONT_STYLE`) freigeben — das Handle ist sofort ungültig; war sie die aktive, gilt wieder die eingebaute; doppelt freigeben ist still |
| `FONT_LOAD_SDF(path$, size[, chars$])` → FONT | eine Schrift, die bei **jeder** Größe scharf bleibt: gebacken als Abstandsfeld, gezeichnet mit einem Shader, der die Kante einen Punkt weich hält. Eine gewöhnliche Schrift backt die Laufzeit in jeder Größe bis 256 Punkte nach; darüber und unter einer vergrößernden Zeichenmatrix verschwimmt sie. Ohne `chars$` ASCII und Latin-1 samt €; das Backen kostet je Zeichen mehr als bei `LOADFONT` (rund 130 ms für diese Auswahl) — bisher `LOADFONT_SDF` |
| `FONT_HAS_GLYPH(font, char$)` → BOOLEAN | hat die Schrift selbst ein Zeichen dafür? Wenn nicht, zeichnet `TEXT` es mit der Ausweich-Schrift; `-1` = eingebaute Schrift |
| `FONT_GLYPH_WIDTH(font, chars$, size)` → FLOAT | wie weit `TEXT` nach diesem Zeichen weiterrückt, bei `size` Punkten — gemessen wie `TEXT_WIDTH`, ohne die aktive Schrift umzustellen |
| `FONT_GLYPH_BOX(font, char$, size)` → TUPLE | das Rechteck `(x, y, breite, hoehe)`, das die Glyphe wirklich bedeckt, relativ zu dem Punkt, an den `TEXT(x, y, char$)` sie bei `size` setzt — aus der Schriftdatei gelesen. Damit sitzt ein Zeichen genau: mittig in einem Knopf, ein Notenschlüssel auf seiner Linie |
| `FONT_BASELINE(font, size)` → FLOAT | wie weit unter der Oberkante, an die `TEXT` den Text setzt, die Grundlinie liegt |
| `FONT_TO_IMAGE(font[, first[, last]])` → IMAGE | die Zeichen `first`..`last` (Vorgabe 32..126, höchstens 256) als Bild im Format von `LOADFONT_IMAGE`: jedes Zeichen weiß in einem durchsichtigen Feld, Magenta (`&HFF00FF`) außen und dazwischen. So wird aus einer Vektorschrift eine Pixelschrift, die man nachbearbeiten und mit `LOADFONT_IMAGE(bild, &HFF00FF, first)` wieder laden kann |
| `FONT_LIGATURES(font, on)` | die **Ligaturen** und die Unterschneidung einer mit `LOADFONT` geladenen Schrift ein- oder ausschalten: ihr Text geht dann durch die Textformung (fi-Ligaturen, die Zeichenverbindungen einer Programmierschrift, enger gesetzte Paare wie „AV“) |
| `FONT_SET(font[, size])` | aktive Schrift setzen; `SETFONT(-1)` = Default-Font. Ohne `size` gilt danach die Größe, mit der die Schrift geladen wurde; mit `size` wird ab jetzt so groß gezeichnet (wie `SETFONT` + `TEXT_SIZE`) -- scharf laden, klein zeichnen: `SETFONT(LOADFONT("sans", 32), 16)` — bisher `SETFONT` |
| `TEXT_SET_SPACING(px)` | Buchstabenabstand für TTF (nativ) — bisher `TEXT_SPACING` |
| `TEXT_LINE_SPACING(px)` | Zeilenabstand für mehrzeiligen Text |

`LOADFONT` lädt eine eigene TrueType-/OpenType-Schrift; `TEXT_SIZE` skaliert sie
anschließend frei. **Eine normale Schrift ohne Pfad:** `LOADFONT("sans", 32)`
nimmt DejaVu Sans aus der Laufzeit — dieselbe wie im PDF, auf jedem System,
mit allen vier Schnitten für `TEXT_STYLE`/`FONT_STYLE`. Vorher brauchte das
einen Pfad wie `C:/Windows/Fonts/segoeui.ttf`, den es unter macOS und Linux
nicht gibt. Eine Datei, die genauso heißt, gewinnt. `TEXT_WIDTH` misst in der **aktiven** Schrift — damit lässt
sich zentrieren/rechtsbündig setzen. Echte Glyphen rendert die native Runtime
(raylib `LoadFontEx`/`DrawTextEx`).

**Scharf in jeder Größe.** Eine Schrift wird in ihrer Ladegröße gebacken;
wird sie in einer anderen gezeichnet (`TEXT_SIZE`, `SETFONT(font, 16)`, eine
gui mit `GUI_SCALE` oder `GUI_WINDOW_ZOOM`), backt die Laufzeit sie beim
ersten Mal in genau dieser Pixelgröße nach und merkt sie sich -- vorher wurde
das Bild der Buchstaben skaliert: größer verschwommen, kleiner dünn und
ungleichmäßig. Lage und Breite kommen weiter aus der geladenen Schrift,
`TEXT_WIDTH` misst also unverändert. Das gilt für jede Schrift aus einer
Datei zwischen 4 und 256 Punkten, auch für die Ausweich-Schriften; eine
Bitmap-Schrift (`LOADFONT_IMAGE`) bleibt, wie sie ist, und eine SDF-Schrift
ist ohnehin scharf. Je Bild werden höchstens vier neue Größen gebacken (je
einige Millisekunden), der Rest im nächsten. `DHRT_NO_SHARP_TEXT=1` schaltet
es ab.

**Fett und kursiv nehmen den echten Schnitt, wenn es ihn gibt.** Zu einer
per `LOADFONT` geladenen Schrift sucht die Laufzeit die Datei des Schnitts
im selben Ordner -- bei Windows-Schriften nach ihren festen Namen
(`segoeui` → `segoeuib`/`segoeuii`/`segoeuiz`, `arial` → `arialbd` …),
sonst nach `-Bold`/`-Italic`/`-BoldItalic` (`NotoSans-Regular.ttf` →
`NotoSans-Bold.ttf`). Geladen wird einmal, in derselben Größe und mit
denselben Zeichen. **Gibt es keinen Schnitt** (die eingebaute Schrift,
eine Bitmap-Schrift, eine Schrift ohne Geschwister), zeichnet die Laufzeit
Fett als zweiten Zug um einen Punkt versetzt und Kursiv mit geneigten
Glyphen -- sichtbar ist der Stil in jedem Fall. Unterstrichen und
durchgestrichen sind Linien in der Textfarbe und gehen mit jeder Schrift.
`TEXT_WIDTH` misst mit dem Stil; `TEXTROT` kennt ihn nicht.

```basic
DIM f AS INTEGER : f = LOADFONT("C:/Windows/Fonts/segoeui.ttf", 32)
SETFONT(f)
TEXT_STYLE("fett")
TEXT(20, 20, "Überschrift", WHITE)
TEXT_STYLE("kursiv+unterstrichen")
TEXT(20, 60, "Hervorgehoben", YELLOW)
TEXT_STYLE("normal")
```

```basic
DIM titlefont AS INTEGER
titlefont = LOADFONT("assets/PressStart2P.ttf", 32)
SETFONT(titlefont)
TEXT_SIZE(32)
DIM w AS INTEGER
w = TEXT_WIDTH("GAME OVER")
TEXT(320 - w \ 2, 100, "GAME OVER", RGB(255, 60, 60))   ' zentriert
SETFONT(-1)                                             ' zurueck zum Default
```

Demo: [examples/87_ttf_fonts.dh](../examples/87_ttf_fonts.dh).

### Umlaute, Euro und fremde Schriften

`TEXT(x, y, "Köln")` zeichnet **Köln**, nicht `K?ln`, und `TEXT(x, y, "12,50 €")`
zeigt das Euro-Zeichen — bis September 2026 war es ein Fragezeichen, ebenso
`ő`, `ł`, `Ω`, `Я`, jedes Kanji und jedes Emoji (gemessen in
[entwurf-eingabemethoden.md](intern/entwurf-eingabemethoden.md)). Dafür sorgen drei
Dinge:

- **Der Grund-Zeichenvorrat** jeder Schrift — der Ausweich-Schrift und jeder
  per `LOADFONT` geladenen — umfasst ASCII, Latin-1, Latin Extended-A/B (die
  Sprachen Mitteleuropas), Griechisch, Kyrillisch, die allgemeine
  Interpunktion (`… – „ “`) und `€`. Enthält die Schriftdatei ein Zeichen
  nicht, zeichnet raylib dort ein `?`; eine Pixel-Schrift für ein Retro-Spiel
  hat oft keine Umlaute.
- **Ohne eigene Schrift springt für fehlende Zeichen eine Ausweich-Schrift
  ein.** Die eingebaute raylib-Schrift kennt ASCII und Latin-1 (Zeichen 32
  bis 255, also auch `äöüÄÖÜß`). Typografische Satzzeichen zeichnet sie als
  ihre einfachen Gegenstücke: `„“”` als `"`, `‚‘’` als `'`, `– —` als `-`,
  `…` als `...` (nur die Anzeige -- der Text bleibt, wie er ist). Was dann
  noch fehlt (etwa `€` oder Kanji), kommt **Zeichen für Zeichen** aus einer
  Systemschrift (Windows: Segoe UI, macOS: SF/Helvetica, Linux:
  DejaVu/Liberation); der Rest der Zeile bleibt in der eingebauten Schrift.
  Bis 2026.27 wechselte bei einem solchen Zeichen die ganze Zeile die Schrift,
  bis 2026-10-01 sogar bei jedem Umlaut. Gedrehter Text (`TEXTROT`) wechselt
  weiterhin als Ganzes, wenn nach dem Ersetzen ein Zeichen fehlt.
- **Glyphen auf Zuruf.** Steht ein Zeichen in keiner geladenen Schrift
  (Kanji, Hangul, Emoji, Arabisch, Hebräisch, Thai), merkt sich die Runtime
  es beim Zeichnen oder Messen und backt es beim nächsten `FLIP` aus der
  passenden Systemschrift nach — Windows: MS Gothic, Malgun Gothic, Segoe UI
  Emoji, Segoe UI; macOS: Arial Unicode; Linux: Noto Sans CJK, sofern
  installiert. Hat die erste Datei der Liste das Zeichen nicht, fragt das
  nächste Bild die nächste (🗘 steht in Segoe UI Symbol, nicht in Segoe UI
  Emoji). Gebacken wird nur, was gebraucht wurde, nicht der ganze Block.
  Gemessen: das erste Bild mit Kanji, Hangul, Emoji und Hebräisch zugleich
  kostet einmalig etwa 100 ms, jedes weitere neue Zeichen etwa 15 ms, danach
  nichts mehr. Das gilt auch in einer selbst geladenen Schrift: fehlt ihr ein
  Zeichen, springt für genau dieses Zeichen die Ausweich-Schrift ein.

Wer den Vorrat selbst bestimmen will, gibt ihn `LOADFONT` als drittes
Argument mit — Blocknamen, deutsch oder englisch, durch Komma getrennt:
`latein`, `griechisch`, `kyrillisch`, `hebraeisch`, `arabisch`, `thai`,
`japanisch`, `chinesisch`, `koreanisch`, `emoji`, `symbole`. Oder gleich die
Zeichen, die das Programm braucht (bei einem Spiel mit festen Texten das
Billigste). Der Grundvorrat ist immer dabei. Ein unbekannter Name ist ein
Fehler, der die bekannten aufzählt.

```basic
DIM jp AS INTEGER
jp = LOADFONT("C:/Windows/Fonts/msgothic.ttc", 24, "japanisch")
SETFONT(jp)
TEXT(10, 10, "東京 こんにちは")
DIM ru AS INTEGER
ru = LOADFONT("assets/schrift.ttf", 20, "kyrillisch, griechisch")
DIM titel AS INTEGER
titel = LOADFONT("assets/titel.ttf", 48, "SPIEL VORBEI 0123456789")   ' nur diese Zeichen
```

**Schriftsammlungen (`.ttc`)** gehen seit demselben Datum: raylib selbst
kann sie nicht lesen und tauschte die Schrift bisher **still** gegen seine
Bitmapschrift — `LOADFONT` gab ein Handle zurück, und der Text erschien in
der falschen Schrift ohne Meldung. Die Runtime löst jetzt die erste Schrift
der Sammlung heraus (die CJK-Schriften von Windows liegen alle nur so vor).
Eine Datei, die trotzdem keine Schrift ergibt, ist ein Fehler.

**Emoji in Farbe.** Emoji kommen in ihren Farben, in `TEXT` wie in der
gui: Die Runtime zeichnet die Farbglyphen der Emoji-Schrift selbst (COLR
bei Segoe UI Emoji, Bitmaps bei Apple Color Emoji und Noto Color Emoji).
Folgen mit Verbinder, Hauttöne und Tastenkappen setzt die Formung zu einem
Zeichen zusammen (👍🏽 ist ein Daumen in einem Hautton, nicht zwei Zeichen).
Die Textfarbe gilt für Emoji nicht, nur ihre Deckkraft. Flaggen fehlen in
Segoe UI Emoji -- unter Windows stehen dort die zwei Buchstaben.

**Grenzen:** Wer eine bestimmte Glyphenform will (japanische statt chinesische Formen),
lädt seine Schrift selbst. Hebräisch und Arabisch stehen von rechts nach
links, Arabisch verbunden ([module-gui.md](module-gui.md#rechts-nach-links)).

### Textformung: indische Schriften und Ligaturen

Manche Schriften entstehen erst beim Setzen: in Devanagari, Bengali,
Tamil und den anderen indischen Schriften verschmelzen Zeichen zu
**Konjunkten** (क + ् + ष = क्ष), ein Vokalzeichen steht **vor** dem
Konsonanten, hinter dem es geschrieben wird (कि); Thai, Lao, Khmer, Myanmar
und Tibetisch stapeln Zeichen. Solche Läufe setzt die Laufzeit mit einer
**Textformung** (rustybuzz, wie HarfBuzz) statt Zeichen für Zeichen -- in
`TEXT`, in jedem `gui`-Widget und beim Messen (`TEXT_WIDTH`), mit der
eigenen Schrift oder der Ausweich-Schrift des Systems (Windows: Nirmala UI,
Leelawadee UI, Myanmar Text, Microsoft Himalaya; macOS: Kohinoor; Linux:
die Noto-Schriften).

Mit `FONT_LIGATURES(font, TRUE)` geht **jeder** Text dieser Schrift durch
die Formung: Ligaturen (fi, die Zeichenverbindungen einer Programmierschrift
wie `=>`), Unterschneidung (AV rückt zusammen) und was die Schrift sonst an
Regeln mitbringt. Aus per Vorgabe -- gewöhnlicher Text bleibt beim
schnellsten Weg.

In Textfeldern und Textbereichen springen Pfeile und Klick über eine
ganze Silbe (क्षि, ein Akzent mit seinem Buchstaben) statt in sie hinein;
die Rücktaste nimmt ein Zeichen nach dem anderen zurück, wie Tastaturen für
indische Schriften es gewohnt sind. Nachgebildetes Fett und Kursiv
(`TEXT_STYLE`) gilt auch in geformtem Text.

`TEXT_WIDTH` misst denselben Weg, den `TEXT` zeichnet — auch über die
Ausweich-Schriften hinweg: ein zentrierter Text mit Umlaut oder Kanji sitzt
dort, wo er gemessen wurde.

**Eingabemethoden (IME).** Wer Japanisch oder Chinesisch über eine
Eingabemethode tippt, sieht in einem `gui`-Textfeld die Umwandlung
unterstrichen an der Schreibmarke und bekommt das Bestätigte direkt
eingefügt (Windows; siehe [module-gui.md](module-gui.md#barrierefreiheit)).
Ohne Textfeld mit Fokus — `INKEY$`, das `ui`-Modul — kommt das Bestätigte
wie getippt über die Tipp-Warteschlange, die 256 Zeichen je Bild fasst
(raylibs Vorgabe von 16 hätte einen bestätigten Satz still gekürzt).

## Bilder

| Funktion | Zweck |
|---|---|
| `IMAGE_LOAD(path$)` → IMAGE | Datei laden: PNG, JPG, BMP, GIF (das erste Bild), QOI, DDS, WebP (das erste Bild), TIFF und SVG (in seiner natürlichen Größe, siehe unten); auch unter Windows mit Umlauten im Pfad. HEIC (iPhone-Fotos) liest das System selbst: Windows über WIC (mit den Store-Erweiterungen „HEIF-Bilderweiterungen“ und „HEVC-Videoerweiterungen“, auf vielen Rechnern vorinstalliert), macOS über ImageIO, Linux mit libheif (Pakete `libheif1` und `libheif-plugin-libde265`, seit 2026.62); einen eigenen Decoder bringt Drachenhauch nicht mit (C-Code unter LGPL, HEVC patentbelastet) — fehlt er, sagt die Meldung, was hilft, sonst das Foto als JPG speichern — bisher `LOADIMAGE` |
| `IMAGE_LOAD_SVG(path$ [, width = -1, height = -1])` → IMAGE | ein SVG in der gewünschten Größe rastern; nur `width` oder nur `height` hält das Seitenverhältnis, beide ziehen es auf genau diese Größe, ohne Angabe gilt die Größe aus dem SVG (`width`/`height`, sonst die `viewBox`) |
| `IMAGE_FROM_SVG(svg$ [, width = -1, height = -1])` → IMAGE | dasselbe aus einem Text -- ein Sinnbild direkt im Programm oder ein SVG, das das Programm selbst zusammensetzt |
| `IMAGE_IS_SVG(image)` → BOOLEAN | kommt das Bild unverändert aus einem SVG? Dann bleibt es in jeder gezeichneten Größe scharf; nach `IMAGE_DRAW_*` nicht mehr |
| `IMAGE_EXIF$(path$, key$)` → STRING | eine Angabe aus den EXIF-Daten eines Fotos, `""` wenn es sie nicht hat: `"date"` (Aufnahmedatum als `2024-05-17 14:03:22`, wie es `TIME_PARSE` liest), `"orientation"` (`1` aufrecht, `3` auf dem Kopf, `6` um 90° im Uhrzeigersinn zu drehen, `8` gegen ihn; `2`/`4`/`5`/`7` gespiegelt), `"make"`, `"model"`, `"software"`, `"width"`, `"height"`, `"latitude"`, `"longitude"` (Grad mit Komma, Süden und Westen negativ). Liest JPG, PNG, WebP, TIFF und HEIC, ohne Fenster |
| `IMAGE_SET_AUTO_ORIENT(on)` | dreht `IMAGE_LOAD` und `IMAGE_FROM_BUFFER` ein Foto nach seiner EXIF-Ausrichtung, damit ein Hochkant-Foto vom Handy aufrecht steht? Vorgabe `TRUE` (seit 2026.62, vorher lag es quer); `FALSE` lädt die Punkte so, wie sie gespeichert sind. Gilt für Bilder, die danach geladen werden. Ein HEIC dreht der Leser nach der Angabe in seinem Container (`irot`), unabhängig von dieser Einstellung; dessen EXIF-Ausrichtung ist nur Auskunft und wird nicht noch einmal angewandt |
| `IMAGE_GET_AUTO_ORIENT()` → BOOLEAN | die Einstellung von `IMAGE_SET_AUTO_ORIENT` |
| `IMAGE_FREE(image)` | das Bild und seine Grafikspeicher-Textur freigeben -- das Handle ist sofort ungültig; was in diesem Bild schon damit gezeichnet wurde, erscheint beim `FLIP` noch |
| `IMAGEWIDTH(image)`, `IMAGEHEIGHT(image)` → INTEGER | Pixelgröße; gleichwertig `IMAGE_WIDTH`/`IMAGE_HEIGHT` im Namensschema der übrigen `IMAGE_*`-Befehle |
| `IMAGE_GET_PIXEL(image, x, y)` → INTEGER | Pixelfarbe (`&HRRGGBB`) an `(x, y)` lesen; `-1` bei Index außerhalb. Gegenstück zu `PLOT` (schreiben) — für Kollision per Pixel, Maskierung, Farb-Sampling — bisher `GETPIXEL` |
| `IMAGE_GET_ALPHA(image, x, y)` → INTEGER | Deckkraft an `(x, y)`, `0..255`; `-1` bei Index außerhalb. Nötig, weil `GETPIXEL` eine **Farbe** liefert und dort Deckkraft 0 *deckend* bedeutet — ein durchsichtiger Punkt käme als schwarzer zurück — bisher `GETALPHA` |
| `DRAWIMAGE(image, x, y, w = -1, h = -1, angle_deg = 0.0, tint = -1, flip_x = FALSE, flip_y = FALSE, sx = 0, sy = 0, sw = -1, sh = -1)` | Bild bei (x, y) zeichnen. Alles Weitere geht benannt: `w`/`h` Zielgröße, `angle_deg` Grad um die Mitte, `tint` Tönung (ihr Alpha ist die Deckkraft), `flip_x`/`flip_y` spiegeln, `sx, sy, sw, sh` ein Ausschnitt — etwa `DRAW_IMAGE(held, x, y, angle_deg: 30, flip_x: TRUE)` |
| `DRAW_IMAGE_PART(image, sx, sy, sw, sh, x, y)` | Sub-Rechteck aus Sheet zeichnen — bisher `DRAWIMAGEPART` |
| `DRAW_IMAGE_PART_EX(image, sx, sy, sw, sh, x, y, w, h [, color])` | Sub-Rechteck auf die Größe `w` x `h` gezogen; `color` tönt es, ihr Alpha ist die Deckkraft (`RGBA(255, 255, 255, 128)` = halb durchsichtig) — bisher `DRAWIMAGEPARTEX` |
| `DRAW_IMAGE_FLIPPED(image, x, y[, flip_x[, flip_y]])` | mit Spiegelung — bisher `DRAWIMAGEFLIPPED` |
| `DRAW_IMAGE_ROT(image, x, y, angle_deg[, scale[, tint]])` | **zentriert** auf (x,y), um `angle_deg` **Grad** gedreht (um die Mitte), optional skaliert + getönt. Ideal für rotierte Sprites / `physics2d` (`angle_deg = DEG(PHYS2D_BODY_ANGLE(...))`). Camera-aware. — bisher `DRAWIMAGEROT` |
| `DRAW_IMAGE_9(image, x, y, width, height, left, top, right, bottom[, tint])` | **9-Slice**: das Bild in das Rechteck gestreckt, die vier Ecken in ihrer Größe, die Ränder nur in einer Richtung, die Mitte in beiden — für Rahmen, Panels und Knöpfe, die beliebig groß werden, ohne zu verzerren. Ränder in Pixeln des Bildes; passt das Ziel nicht, werden die Ecken im Verhältnis kleiner. Camera-aware. — bisher `DRAWIMAGE9` |

```basic
SCREEN(320, 240, "Bilder", 2)

DIM hero AS IMAGE
hero = LOADIMAGE("assets/hero.png")
PRINT "Bild ist ", IMAGEWIDTH(hero), "x", IMAGEHEIGHT(hero)

WHILE NOT QUITREQUESTED()
    CLS()
    DRAWIMAGE(hero, 100, 100)
    DRAWIMAGEFLIPPED(hero, 150, 100, TRUE, FALSE)   ' horizontal gespiegelt
    FLIP()
    SLEEP(16)
WEND
```

Für animierte Sprites mit Frame-Logik siehe [Sprite-Modul](module-sprite.md). Für Effekte wie Skalieren, Rotieren, Tinten siehe [imgfx-Modul](module-imgfx.md).

**SVG -- scharf in jeder Größe.** Ein SVG ist eine Zeichnung, kein
Punktebild. `LOADIMAGE("logo.svg")` rastert es in seiner natürlichen
Größe; wird es größer oder kleiner gezeichnet (`DRAWIMAGE(bild, x, y, 200,
200)`, ein `GUI_IMAGE`, ein Sinnbild in der Werkzeugleiste bei `GUI_SCALE`
oder `GUI_WINDOW_ZOOM`), rastert die Laufzeit es in genau dieser Größe neu
und merkt sich die Fassung -- es bleibt scharf, statt zu verschwimmen oder
pixelig zu werden. Das gilt, bis das Bild bemalt wird (`IMAGE_DRAW_*`);
`IMAGE_IS_SVG` sagt, ob es noch so ist. Text im SVG nimmt die Schriften des
Systems, sonst die eingebauten DejaVu-Schriften; relative Verweise
(`<image href="foto.png">`) gelten vom Ordner der SVG-Datei aus. Gelesen
wird mit resvg (reines Rust), auch gepackt als `.svgz`. Beispiele:
`examples/svg_zoom.dh` (neben einer Punkte-Kopie), `examples/svg_gui.dh`
(in der gui) und `examples/svg_datei/main.dh` (aus einer Datei).

```basic
DIM logo AS IMAGE = LOADIMAGE("logo.svg")
DIM stern AS IMAGE = IMAGE_FROM_SVG("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><path d='M5 0 L6.2 3.8 L10 3.8 L6.9 6.1 L8.1 10 L5 7.6 L1.9 10 L3.1 6.1 L0 3.8 L3.8 3.8 Z' fill='gold'/></svg>", 32)
SCREEN(400, 300)
WHILE NOT QUITREQUESTED()
    CLS(&H202030)
    DRAWIMAGE(logo, 20, 20, 240, 240)
    DRAWIMAGE(stern, 300, 40)
    FLIP()
WEND
```

**Asset-Cache:** `LOADIMAGE` und `LOADSOUND` cachen ihre Ergebnisse automatisch. Mehrfache Aufrufe mit demselben (oder gleichbedeutendem) Pfad liefern dasselbe Bild zurück, ohne Disk-IO. Cache-Schlüssel sind sowohl der rohe Pfad als auch der normalisierte Absolut-Pfad, sodass verschiedene Schreibweisen (`"x.png"`, `"./x.png"`, absolut) denselben Eintrag treffen. Ein Bild oder Klang gilt, solange seine Datei unverändert ist: Wurde sie inzwischen neu geschrieben (andere Größe oder Änderungszeit), lädt `LOADIMAGE`/`LOADSOUND` sie neu und liefert ein neues Handle; das alte bleibt gültig. Zwei Ladeaufrufe mit demselben Pfad liefern **dasselbe** Handle — `IMAGE_FREE`/`SOUND_FREE` gibt es für beide frei, danach lädt der nächste Aufruf neu.

## Asset-Preloader

`LOAD_ASSETS(manifest_path$)` → INTEGER

Lädt alle Bilder und Sounds aus einem JSON-Manifest vorab in den Cache. Nach dem Preload sind alle nachfolgenden `LOADIMAGE`/`LOADSOUND`-Aufrufe Cache-Hits (kein Disk-IO mehr), auch über den Alias. Liefert die Gesamtanzahl geladener Assets. (Bis 2026.54 blieb die Sektion `sounds` still liegen.)

**Manifest-Format:**

```json
{
  "images": {
    "player": "sprites/player.png",
    "enemy":  "sprites/enemy.png"
  },
  "sounds": [
    "sfx/jump.wav",
    "music/level1.ogg"
  ]
}
```

Beide Sektionen sind optional. Jede kann **Object** (Alias → Pfad) ODER **Liste** (nur Pfade) sein.

**Pfade** sind relativ zum Manifest-Verzeichnis (nicht zum laufenden Skript). So kann man `assets/manifest.json` zentral pflegen.

**Aliasing:** Bei Dict-Form trifft sowohl `LOADIMAGE("player")` als auch `LOADIMAGE("sprites/player.png")` den Cache. Das macht den Skript-Code lesbar (`LOADIMAGE("player")`), während im Manifest die echten Pfade stehen.

**Reihenfolge:** Nach `SCREEN(...)` aufrufen, damit Bilder direkt `convert_alpha`-optimiert werden.

```basic
SCREEN(640, 480, "Mein Spiel")

' Einmal: alle Assets laden
DIM n AS INTEGER
n = LOAD_ASSETS("assets/manifest.json")
PRINT n; " Assets geladen"

' Im Spiel: per Alias darauf zugreifen
DIM hero AS IMAGE
hero = LOADIMAGE("player")    ' Cache-Hit (Alias)
```

Vollständiges Beispiel: [examples/75_preloader.dh](../examples/75_preloader.dh).

## Sprite-Atlas

Ein **Sprite-Atlas** ist EIN großes Bild mit benannten Sub-Rects (`x, y, w, h`). Statt 50 einzelner PNG-Dateien hat man ein Atlas-PNG + ein Manifest — und spricht die Teile mit ihrem Namen an statt mit selbst ausgerechneten Rechtecken.

| Funktion | Zweck |
|---|---|
| `ATLAS_LOAD(path$)` → SPRITE_ATLAS | Atlas aus JSON-Manifest laden |
| `ATLAS_FREE(atlas)` | den Atlas und sein Bild freigeben (das Bild nur, wenn kein anderer Atlas es braucht und das Programm es nicht selbst mit `LOADIMAGE` geladen hat); doppelt freigeben ist still |
| `ATLAS_DRAW(atlas, name$, x, y[, tint])` | einzelnes Sub-Sprite zeichnen (Camera-aware) |
| `ATLAS_DRAW_FLIPPED(atlas, name$, x, y[, flip_x[, flip_y[, tint]]])` | Sub-Sprite mit Spiegelung (X/Y, je `TRUE`/`FALSE` oder `1`/`0`); optional `tint` |
| `BATCH_DRAW(atlas, name$, x, y[, tint])` | **Zweitname für `ATLAS_DRAW`** — zeichnet sofort, sammelt nichts |
| `BATCH_FLUSH()` | **tut nichts** (No-Op) — nur damit alter Code weiterläuft |

**Manifest-Format:**

```json
{
  "image": "tiles.png",
  "sprites": {
    "tile_grass": [0,  0, 16, 16],
    "tile_water": [16, 0, 16, 16],
    "player":     [0, 16, 24, 32]
  }
}
```

Rects sind `[x, y, w, h]` (Pixel im Atlas). Image-Pfad relativ zum Manifest.

**Pattern für Tilemaps** (viele Sprites pro Frame):

```basic
DIM atlas AS SPRITE_ATLAS
atlas = ATLAS_LOAD("assets/tiles_atlas.json")

' Pro Frame 600 Tiles -- jeder Aufruf zeichnet sofort (siehe Hinweis unten).
FOR row = 0 TO 19
    FOR col = 0 TO 29
        BATCH_DRAW(atlas, "tile_grass", col * 16, row * 16)
    NEXT
NEXT
BATCH_FLUSH()   ' No-Op -- gezeichnet wurde schon oben, Zeile fuer Zeile
```

> **Kein echtes Bündeln.** In `dhrt` ist `BATCH_DRAW` derselbe Aufruf wie `ATLAS_DRAW`
> (ein Zweig im Dispatch), und `BATCH_FLUSH()` tut gar nichts. Die Runtime arbeitet als
> **Aufzeichnungs-Modell**: jeder Zeichenbefehl hängt sofort ein `Cmd` an die aktive
> Ebene, und `FLIP()` spielt alle Ebenen in Z-Reihenfolge ab. Es gibt also nichts zu
> sammeln und **keine Ersparnis an Zeichenaufrufen** — bau deine Darstellung nicht
> darauf. Die Namen stammen aus der früheren pygame-Engine, wo sich Surface-Blits
> tatsächlich zu einem Aufruf zusammenfassen ließen; sie bleiben nur erhalten, damit
> alter Code weiterläuft. Wer wirklich viele gleichartige Dinge zeichnet, nimmt die
> Massen-Builtins (`PLOTS`, `BOXES`, `CIRCLES`, `LINES`) — die sparen echten Aufwand.
> Ein Zoom über `CAMERA_SET` wirkt auf `ATLAS_DRAW`/`BATCH_DRAW` gleichermaßen.

**Flipping für Charakter-Sprites:** `ATLAS_DRAW_FLIPPED(atlas, name$, x, y[, flip_x[, flip_y[, tint]]])` spiegelt das Sub-Sprite an X- oder Y-Achse. `flip_x`/`flip_y` akzeptieren `TRUE`/`FALSE` **oder** `1`/`0` (fehlend = `FALSE`); `tint` ist ein optionaler 7. Farb-Parameter. Klassisches Pattern für Walk-Animationen: nur eine Richtung (rechts) im Atlas, links wird per Flip abgeleitet:

```basic
DIM flip AS BOOLEAN
flip = CHAR_FACING(player) = -1     ' -1 = nach links
ATLAS_DRAW_FLIPPED(mario, "walk_a", x, y, flip, FALSE)
```

Flip erzeugt pro Aufruf ein frisch gespiegeltes Bild. Für viele wiederholte Flips desselben Sprites lohnt es sich, die gespiegelte Variante einmal vorberechnet als IMAGE zu cachen — für einen einzelnen Player-Sprite pro Frame ist der Overhead aber vernachlässigbar.

Vollständiges Beispiel: [examples/76_layers_atlas.dh](../examples/76_layers_atlas.dh).

## Z-Layer-Rendering

Z-Layer geben dir explizite Render-Reihenfolge: Hintergrund → Sprites → UI, ohne dass du die Draw-Reihenfolge im Code akribisch verwalten musst.

Ein Layer ist eine **Befehlsliste** mit einem z-Wert — kein Bildspeicher. Jeder
Zeichenaufruf hängt einen Eintrag an die gerade aktive Liste; `FLIP` sortiert die
Listen nach z (niedrigstes = hinten) und spielt sie in dieser Reihenfolge ab.
Das ist dasselbe Aufzeichnungs-Modell wie bei
[`BATCH_DRAW`](#sprite-atlas) — es gibt keine Zwischenbilder, die man auslesen
oder einzeln überblenden könnte.

| Funktion | Zweck |
|---|---|
| `LAYER_DEFINE(name$, z)` | Layer mit explizitem z registrieren (re-define aktualisiert nur z) |
| `LAYER(name$)` | aktiven Draw-Target auf Layer umschalten (auto-Define wenn neu) |
| `LAYER_END()` | zurück zum Main-Buffer (optional, FLIP macht's auch) |
| `LAYER_CLEAR(name$)` | Liste eines Layers manuell leeren (selten, `FLIP` leert ohnehin alle) |

**Klassisches Game-Loop-Pattern:**

```basic
LAYER_DEFINE("bg",      0)
LAYER_DEFINE("sprites", 10)
LAYER_DEFINE("ui",      100)

WHILE NOT QUITREQUESTED()
    LAYER("bg")
    CLS(RGB(20, 20, 50))
    DRAWIMAGE(parallax, 0, 0)

    LAYER("sprites")
    DRAWIMAGE(player, px, py)
    DRAWIMAGE(enemy, ex, ey)

    LAYER("ui")
    TEXT(10, 10, "Score: " + STR$(score))

    FLIP()    ' spielt die Ebenen in z-Order ab und leert sie danach
WEND
```

**Nach jedem `FLIP` sind die Listen leer** — du musst sie nicht selbst leeren. Wo
ein Layer nichts gezeichnet hat, bleibt schlicht sichtbar, was darunter liegt.
Wenn ein Layer einen deckenden Hintergrund haben soll (z.B. der bg-Layer):
`CLS(...)` als ersten Zeichenaufruf auf dem Layer.

**Backwards-Compat:** Code ohne `LAYER_*`-Calls läuft unverändert direkt auf den Main-Buffer.

**Camera-Hinweis:** Camera ist global, gilt für alle Layer. Für UI ohne Camera-Effekt (z.B. HUD): vor dem `LAYER("ui")`-Draw `CAMERA_RESET()` rufen (benötigt `IMPORT "camera"`).

**Layer + Atlas kombiniert** (vollständig in [examples/76_layers_atlas.dh](../examples/76_layers_atlas.dh)):

```basic
LAYER("bg")
FOR each tile:
    BATCH_DRAW(atlas, "tile_grass", x, y)
NEXT
BATCH_FLUSH()     ' No-Op; die Tiles haengen laengst an der bg-Liste
LAYER("ui")       ' schaltet nur die aktive Liste um -- nichts geht verloren
TEXT(10, 10, "Score: " + STR$(score))
FLIP()
```

## Tilemap

`DRAWTILEMAP(tileset, map, tileW, tileH, screenX, screenY)`

Zeichnet eine 2D-Karte aus Tile-Indizes. `tileset` ist ein Sheet, dessen Frames horizontal+vertikal angeordnet sind. `map` ist ein 2D `ARRAY OF INTEGER` mit Tile-Nummern (`-1` = transparent, kein Tile).

```basic
SCREEN(320, 240, "Tilemap-Demo", 2)

DIM tileset AS IMAGE
tileset = LOADIMAGE("assets/tileset.png")    ' z.B. 64x16, 4 Tiles a 16x16

DIM map[10, 15] AS INTEGER
DIM r AS INTEGER
DIM c AS INTEGER
FOR r = 0 TO 9
    FOR c = 0 TO 14
        IF r = 0 OR r = 9 OR c = 0 OR c = 14 THEN
            map[r, c] = 1                    ' Wand-Tile
        ELSE
            map[r, c] = 0                    ' Boden-Tile
        END IF
    NEXT
NEXT

WHILE NOT QUITREQUESTED()
    CLS()
    DRAWTILEMAP(tileset, map, 16, 16, 0, 0)
    FLIP()
    SLEEP(16)
WEND
```

`map[r, c]` ist `[zeile, spalte]`. Auflösung der Tile-Frames im Sheet: `tiles_pro_zeile = sheet_breite / tileW`.

## Sound und Musik

| Funktion | Zweck |
|---|---|
| `SOUND_LOAD(path$)` → SOUND | Sample laden (kurze Effekte: WAV, OGG) — bisher `LOADSOUND` |
| `SOUND_PLAY(s[, loops[, volume]])` | abspielen: `loops` 0 einmal (Vorgabe), -1 endlos, n Wiederholungen wie bei `AUDIO_PLAY` (bis 2026.53 ging `loops` verloren); volume=1.0 — bisher `PLAYSOUND` |
| `SOUND_STOP(s)` | den Sound anhalten — bisher `STOPSOUND` |
| `SOUND_FREE(s)` | Sound stoppen **und seinen Puffer freigeben** — gegen Puffer-Akkumulation bei vielen `AUDIO_TONE`/`AUDIO_SFX`/`AUDIO_NOISE`-Noten (langer Song). Der Handle bleibt gültig, erneutes Abspielen wirft einen Fehler — bisher `UNLOADSOUND` |
| `AUDIO_SOUND_COUNT()` → INTEGER | Anzahl lebender (nicht freigegebener) Sound-Slots — Diagnose gegen Sound-Lecks |
| `MUSIC_PLAY(path$[, loops[, volume]])` | längere Datei streamen (`.ogg`/`.mp3`/`.flac` **+ Tracker-Module `.mod`/`.xm`** — echter Amiga-Sound); `loops` n > 0 Wiederholungen, 0 und -1 endlos (die Vorgabe; 0 wie in alten Programmen) — bisher `PLAYMUSIC` |
| `MUSIC_STOP()` | stoppen — bisher `STOPMUSIC` |

```basic
DIM coin_snd AS SOUND
coin_snd = LOADSOUND("assets/pickup.wav")

PLAYMUSIC("assets/menu.ogg", -1, 0.7)        ' Endlos, 70% Lautstärke

' Im Game-Loop, wenn Coin gesammelt:
PLAYSOUND(coin_snd)
```

## Viele Formen auf einmal

Wer tausend Sterne zeichnet, ruft nicht tausendmal `PLOT`. Die Massen-Befehle
nehmen Arrays und erledigen alles in einem Aufruf — das spart den Aufwand pro
Befehl, nicht das Zeichnen selbst.

| Funktion | Zweck |
|---|---|
| `PLOTS(xs, ys, color [, count])` | viele Pixel; `color` als Zahl gilt für alle, als ARRAY je Pixel |
| `BOXES(x1s, y1s, x2s, y2s, color [, count])` | viele Rechtecke |
| `CIRCLES(xs, ys, rs, color [, count])` | viele Kreise |
| `LINES(x1s, y1s, x2s, y2s, color [, count])` | viele Linien |

**`anzahl` weglassen heißt „das ganze Array"** — ein fest dimensionierter Puffer
schleppt seine ungenutzten Plätze also mit ins Bild. Wer nur die ersten `n`
Einträge belegt hat, muss `n` mitgeben.

## Texturen erzeugen

Bilder ohne Bilddatei — für Hintergründe, Lichter und Muster, die man nicht
mitliefern will. Alle liefern ein IMAGE, das sich wie ein geladenes zeichnen
lässt.

| Funktion | Zweck |
|---|---|
| `GENTEX_COLOR(width, height, color)` | einfarbige Fläche |
| `GENTEX_GRADIENT(width, height, color1, color2 [, vertical])` | linearer Verlauf |
| `GENTEX_GRADIENT_BOX(w, h, density, c1, c2)` | rechteckiger Verlauf von innen nach außen — Vignetten |
| `GENTEX_RADIAL(w, h, inner_color, outer_color [, density])` | runder Verlauf von der Mitte nach außen — weiche Lichter und Glows, additiv gezeichnet. `density` (0..1, Vorgabe 0) ist der Anteil des Radius in voller Innenfarbe: 0 = weich ab der Mitte, 1 = Scheibe; mehr ist ein Fehler |
| `GENTEX_CHECKED(width, height, cell_x, cell_y, color1, color2)` | Schachbrett |
| `GENTEX_PERLIN(width, height, scale)` | Perlin-Rauschen — Wolken, Gelände, Marmor |
| `GENTEX_CELLULAR(w, h, tile)` | Zellrauschen (Voronoi) — Steinboden, Risse, Schuppen |
| `GENTEX_NOISE(w, h, fraction)` | Weißrauschen — Sternenfelder, Filmkorn |

## Render-Ziele

Ein Render-Ziel ist eine Fläche außerhalb des Bildschirms, auf die man zeichnet
wie auf das Fenster — für Spiegel, Minikarten, Bild-im-Bild oder Nachzieheffekte.

| Funktion | Zweck |
|---|---|
| `RENDERTARGET_NEW(w, h [, keep])` → INTEGER | Ziel anlegen. `keep = TRUE` lässt den Inhalt über das Bild hinaus stehen — die Voraussetzung für Schweife |
| `RENDERTARGET_FREE(rt)` | das Ziel und seinen Grafikspeicher freigeben — nicht, solange hineingezeichnet wird (erst `RENDERTARGET_END`); doppelt freigeben ist still |
| `RENDERTARGET_BEGIN(target)` | ab jetzt dorthin zeichnen |
| `RENDERTARGET_END()` | zurück auf das Fenster -- fehlt es vor `FLIP`, hält FLIP mit einer Meldung an (sonst ginge das ganze Bild ins Ziel) |
| `RENDERTARGET_DRAW(rt, x, y [, scale [, tint [, mirrored]]])` | das Ziel wie ein Bild aufs Fenster stempeln, oder zwischen `RENDERTARGET_BEGIN` und `END` in ein anderes Ziel |
| `RENDERTARGET_CLEAR(rt [, color])` | von Hand leeren — nötig, wenn `behalten` an ist |
| `RENDERTARGET_IMAGE(rt)` → IMAGE | der Inhalt als Bild — was seit `RENDERTARGET_BEGIN` gezeichnet wurde, wird dafür **sofort** abgespielt, nicht erst beim `FLIP`. So kommt ein Diagramm in ein PDF (`PDF_IMAGE`) oder eine Datei (`IMAGE_SAVE`) |

Ohne `behalten` wird das Ziel zu Beginn jedes Bildes durchsichtig geleert. Ein
Schweif entsteht dagegen so: `behalten = TRUE`, und pro Bild ein
`BLEND_MODE("mult")` mit einer dunkelgrauen Vollbild-`BOX` darüber — das lässt
Altes verblassen, statt es zu löschen.

Ein Ziel lässt sich auch in ein **anderes Ziel** zeichnen, etwa eine Minikarte
in eine Szene, die danach durch einen Shader geht. In welcher Reihenfolge man
die Ziele füllt, ist gleich: gezeigt wird der Stand dieses Bildes. Zeichnen
sich zwei Ziele gegenseitig, sieht das zuerst begonnene vom anderen das Bild
davor — so entstehen Rückkopplungen. (Bis 2026.62 tat `RENDERTARGET_DRAW` in
einem anderen Ziel nichts.)

**Sich selbst** kann ein Ziel nicht zeichnen, `RENDERTARGET_END` meldet das als
Fehler; dafür nimmt man ein zweites dazwischen.

## Shader und Post-Processing

| Funktion | Zweck |
|---|---|
| `SHADER_LOAD(src$)` → INTEGER | Fragment-Shader laden — aus einer Datei oder direkt als Quelltext; ein Fehler, wenn er sich nicht übersetzen lässt (die Meldung des Treibers steht davor; bis 2026.53 `-1`). Ein Name ohne `;`, `{` und Zeilenumbruch ist ein Dateiname: fehlt die Datei, ist das ein Fehler, der den Ort nennt |
| `SHADER_FREE(shader)` | den Shader freigeben — das Handle ist sofort ungültig; läuft er als `POSTFX`, ist der Effekt aus; doppelt freigeben ist still |
| `POSTFX(shader [, scale])` | jedes fertige Bild durch diesen Shader schicken; `-1` schaltet ab. `scale` (0.25..1, Vorgabe 1) lässt den Shader in kleinerer Auflösung rechnen und vergrößert das Ergebnis weich — für aufwendige Shader auf schwachen Grafikchips (bei 0.7 etwa die Hälfte der Arbeit); Text im Bild wird dabei etwas weicher |
| `SHADER_SET(shader, name$, v)` | eine Zahl an ein `uniform float` geben |
| `SHADER_SET2(shader, name$, x, y)` | zwei Werte (`vec2`) |
| `SHADER_SET3(shader, name$, x, y, z)` | drei Werte (`vec3`) |
| `SHADER_SET_ARRAY(shader, name$, values)` | ein `uniform float[]` aus einem `ARRAY OF FLOAT` füllen — Lichtpositionen, Verlaufsstufen |
| `SHADER_SET_MATRIX(shader, name$, mat)` | eine `MAT4` aus [`m3d`](module-m3d.md) übergeben |
| `SHADER_SET_TEXTURE(shader, name$, image)` | einen **zweiten** Sampler belegen — Masken, Paletten, Überblendungen |

Gibt es den Namen im Quelltext des Shaders nicht, warnt jeder `SHADER_SET*`
einmal je Shader und Name auf der Fehlerausgabe, mit Datei und Zeile
(`spiel.dh:12: Warnung: …`), und schlägt den ähnlichsten vor -- in GLSL zählt Groß/klein, `Zeit` ist nicht `zeit`. Ein deklariertes
Uniform, das der Shader nicht benutzt, bleibt still (der Treiber wirft es weg,
das ist harmlos).

`SHADER_SET_TEXTURE` wird gemerkt und erst beim Zeichnen gesetzt. Der Grund ist
eine Eigenheit von raylib: die Zuweisung wirkt auf das *gerade aktive*
Shader-Programm, außerhalb des Zeichnens landete sie also am falschen — und der
Sampler bliebe schwarz.

## Eingabe: Tastatur und Maus

| Funktion | Zweck |
|---|---|
| `KEY_DOWN(key)` → BOOLEAN | TRUE **solange** die Taste `key` (eine `KEY_*`-Konstante oder ein Buchstabe) gehalten wird — jedes Frame erneut. Für Bewegen/Lenken. — bisher `KEYPRESSED` |
| `KEY_HIT(key)` → BOOLEAN | TRUE nur in **dem einen Frame**, in dem die Taste heruntergeht. Für Schießen, Springen, Umschalten. — bisher `KEYHIT` |
| | *Buchstaben:* `KEY_A`…`KEY_Z` sind die klare Schreibweise. `ASC("s")` und `ASC("S")` meinen beide dieselbe Taste — bis 2026-08-31 traf die **große** Schreibweise still gar nichts, was wie ein vergessener Aufruf aussah. |
| | *Lage oder Beschriftung:* ein Tastencode meint die **Lage** der Taste nach der US-Tastatur — `KEY_Z` ist auf einer deutschen Tastatur die Taste mit dem Y, auf einer französischen die mit dem W. Für WASD ist das richtig. Für Kürzel wie Strg+Z schreibt man den **Buchstaben als Text**: `KEYHIT("z")` meint die Taste, auf der das Z steht (auch für `KEYPRESSED`, `KEYRELEASED`, `KEYREPEAT`; Buchstaben, Ziffern und das Leerzeichen). |
| `KEY_RELEASED(key)` → BOOLEAN | TRUE in dem Frame, in dem die Taste losgelassen wird — etwa „aufladen und beim Loslassen feuern“ — bisher `KEYRELEASED` |
| `KEY_REPEAT(key)` → BOOLEAN | wie `KEYHIT`, feuert beim Halten aber zusätzlich mit der System-Tastenwiederholung. Für Textcursor und Mengen-Eingabe. — bisher `KEYREPEAT` |
| `MOUSE_X()`, `MOUSE_Y()` → INTEGER | aktuelle Mausposition (in logischen Pixeln) — bisher `MOUSEX`, `MOUSEY` |
| `MOUSE_DOWN(n)` → BOOLEAN | TRUE wenn Maustaste n gedrückt — **`0`=links, `1`=rechts, `2`=mitte** (raylib-Reihenfolge: rechts vor mitte!) — bisher `MOUSEBUTTON` |
| `MOUSE_WHEEL()` → INTEGER | Mausrad-Delta seit dem letzten Aufruf (+ hoch / − runter / 0) — bisher `MOUSEWHEEL` |
| `MOUSE_SET_VISIBLE(on)` | OS-Cursor zeigen/verstecken — verstecken, wenn das Spiel ein eigenes Fadenkreuz/Cursor-Sprite zeichnet — bisher `MOUSE_VISIBLE` |
| `MOUSE_SET_LOCK(on)` | Cursor **fangen**: verstecken + im Fenster einsperren (relative Bewegung) — für First-Person-/Kamera-Maussteuerung; `FALSE` gibt frei — bisher `MOUSE_LOCK` |
| `MOUSE_HIDDEN()` → BOOLEAN | ist der Cursor gerade versteckt/gefangen? |
| `SCREEN_WIDTH()`, `SCREEN_HEIGHT()` → INTEGER | logische Fenstergröße (wie an `SCREEN` übergeben); 0 vor `SCREEN` — bisher `SCREENWIDTH`, `SCREENHEIGHT` |
| `MOUSE_HIT(n)` → BOOLEAN | TRUE nur in **dem einen Frame**, in dem die Maustaste heruntergeht |
| `MOUSE_RELEASED(n)` → BOOLEAN | TRUE in dem Frame, in dem sie losgelassen wird |
| `MOUSE_DELTA_X()`, `MOUSE_DELTA_Y()` → FLOAT | wie weit sich die Maus seit dem letzten Bild bewegt hat — bei `MOUSE_LOCK` stehen `MOUSEX`/`MOUSEY` still, nur das hier bewegt sich noch |
| `MOUSE_WHEEL_X()`, `MOUSE_WHEEL_Y()` → FLOAT | Rad in **beiden** Achsen und als Kommazahl; `MOUSEWHEEL()` kennt nur die senkrechte und rundet — feine Touchpad-Schritte fallen dort auf 0 — bisher `MOUSEWHEEL_X`, `MOUSEWHEEL_Y` |
| `MOUSE_SET_POS(x, y)` | Zeiger an eine Stelle setzen |
| `MOUSE_SET_OFFSET(x, y)` | Versatz, der auf die Mauslage addiert wird, bevor `MOUSE_SCALE` gilt — wenn das Bild versetzt im Fenster liegt — bisher `MOUSE_OFFSET` |
| `MOUSE_SET_SCALE(sx, sy)` | Massstab für die Mauslage: `MOUSEX()` = (roh + Versatz) · sx — wenn ein kleines Bild vergrößert gezeigt wird; 1 = wie vorher — bisher `MOUSE_SCALE` |
| `MOUSE_ON_SCREEN()` → BOOLEAN | ist der Zeiger überhaupt im Fenster? |
| `MOUSE_SET_CURSOR(form$)` | Zeigerform: `default`, `ibeam`, `crosshair`, `hand`, `resize_ew`, `resize_ns`, `resize_nwse`, `resize_nesw`, `resize_all`, `not_allowed`, dazu `warten`, `arbeitet`, `hilfe` (unter Windows die echten Systemzeiger, die Sanduhr dreht sich), `kopieren`, `stift`, `pipette` und eigene aus `MOUSE_CURSOR_NEW`; bleibt stehen und hat Vorrang vor der gui, `auto` gibt den Zeiger an die gui zurück — bisher `MOUSE_CURSOR` |
| `MOUSE_GET_CURSOR$()` | die Zeigerform, die gerade gilt (die des Programms, sonst die der gui, sonst `default`), englisch (`wait`, `pencil` …) — bisher `MOUSE_CURSOR_GET$` |
| `MOUSE_CURSOR_NEW(image, bx, by)` | ein Zeiger aus einem Bild (bis 256x256, Brennpunkt `bx`,`by`); liefert den Namen (`eigen1` ...), der dann für `MOUSE_CURSOR` und `GUI_SET_CURSOR` gilt. Das Bild wird kopiert |
| `KEY_ANY_HIT()` → INTEGER | Code der zuletzt gedrückten Taste, `-1` = keine — fuer Belegungsdialoge |
| `KEY_NAME$(code)` → STRING | Anzeigename einer Taste (`LEER`, `LINKS`, `UMSCHALT`, `F5` …) |
| `INKEY$()` → STRING | zuletzt getipptes Zeichen oder `""` — wartet **nicht**, für Texteingabe im Spielablauf |
| `KEY_WAIT()` → INTEGER | **hält an**, bis eine Taste kommt, und liefert ihren Code (`-1`, wenn das Fenster geschlossen wird): Sondertasten wie die Konstanten (`WAITKEY() = KEY_LEFT`), Buchstaben und Ziffern als ASCII-Großbuchstabe (`ASC("A")`) — bisher `WAITKEY` |

**Ein Klick zwischen zwei Bildern geht nicht verloren.** Kommen Drücken und
Loslassen an, bevor das nächste Bild beginnt (Tippen aufs Touchpad, ein
eingespielter Klick, ein Programm, das gerade langsam läuft), gilt die Taste
ein Bild lang als gedrückt: `MOUSE_HIT` und `MOUSEBUTTON` im einen,
`MOUSE_RELEASED` im nächsten Bild, und ein gui-Knopf löst aus. Vorher sah
niemand einen solchen Klick — raylib liest die Tasten nur einmal je Bild als
Zustand. Für die Tastatur gilt dasselbe (`KEYHIT`/`KEYPRESSED` im einen,
`KEYRELEASED` im nächsten Bild); getippte Zeichen (`INKEY$`, Textfelder) waren
nie betroffen.

**Tasten-Konstanten** (`KEY_*`) sind eingebaut:

```basic
IF KEYPRESSED(KEY_LEFT) THEN
    spieler_x = spieler_x - 2
END IF
IF KEYPRESSED(KEY_SPACE) THEN
    schiessen()
END IF
IF KEYPRESSED(KEY_ESCAPE) THEN
    BREAK
END IF
```

Verfügbare Konstanten:

| Gruppe | Konstanten |
|---|---|
| Sondertasten | `KEY_ESCAPE`, `KEY_RETURN`/`KEY_ENTER`, `KEY_SPACE`, `KEY_TAB`, `KEY_BACKSPACE` |
| Pfeile | `KEY_LEFT`, `KEY_RIGHT`, `KEY_UP`, `KEY_DOWN` |
| Buchstaben/Ziffern | `KEY_A` bis `KEY_Z`, `KEY_0` bis `KEY_9` |
| Funktionstasten | `KEY_F1` bis `KEY_F12` |
| Modifier | `KEY_LSHIFT`, `KEY_RSHIFT`, `KEY_LCTRL`, `KEY_RCTRL`, `KEY_LALT`, `KEY_RALT`, `KEY_LSUPER`, `KEY_RSUPER`, `KEY_CAPSLOCK` — auch `KEY_LEFT_SHIFT`, `KEY_RIGHT_SHIFT`, `KEY_LEFT_CTRL`, `KEY_RIGHT_CTRL`, `KEY_LEFT_ALT`, `KEY_RIGHT_ALT`, `KEY_LEFT_SUPER`, `KEY_RIGHT_SUPER`, `KEY_CAPS_LOCK` |
| Navigation | `KEY_INSERT`, `KEY_DELETE`, `KEY_HOME`, `KEY_END`, `KEY_PAGEUP`/`KEY_PAGE_UP`, `KEY_PAGEDOWN`/`KEY_PAGE_DOWN`, `KEY_NUM_LOCK`, `KEY_SCROLL_LOCK`, `KEY_PRINT_SCREEN`, `KEY_PAUSE` |
| Ziffernblock | `KEY_KP0` bis `KEY_KP9` (auch `KEY_KP_0` bis `KEY_KP_9`), `KEY_KP_ENTER`, `KEY_KP_PLUS`, `KEY_KP_MINUS`, `KEY_KP_MULTIPLY`, `KEY_KP_DIVIDE`, `KEY_KP_PERIOD` |

Der Ziffernblock hat eigene Codes — eine Spielsteuerung darf ihn getrennt von
der oberen Ziffernreihe belegen. Gamepad-Codes (`JOY_BUTTON_A`, `JOY_DPAD_UP`
und Verwandte) stehen in [module-input.md](module-input.md).


```basic
SCREEN(320, 240, "Maus-Demo", 2)

WHILE NOT QUITREQUESTED()
    CLS(RGB(20, 20, 30))
    DIM mx AS INTEGER
    DIM my AS INTEGER
    mx = MOUSEX()
    my = MOUSEY()
    CIRCLE(mx, my, 8, RGB(255, 200, 80))
    IF MOUSEBUTTON(0) THEN
        TEXT(10, 220, "Klick!", RGB(255, 80, 80))
    END IF
    FLIP()
    SLEEP(16)
WEND
```

## Gamepad

Bis zu vier Geräte, durchnummeriert ab 0. Wie bei der Tastatur gibt es „wird
gehalten" und „genau jetzt gedrückt".

| Funktion | Zweck |
|---|---|
| `JOYSTICK_COUNT()` → INTEGER | wie viele Geräte sind angeschlossen? |
| `JOYSTICK_NAME(idx)` → STRING | Name des Geräts, wie es sich meldet |
| `JOYSTICK_DOWN(idx, btn)` → BOOLEAN | wird der Knopf **gehalten**? — bisher `JOYSTICK_BUTTON` |
| `JOYSTICK_HIT(idx, btn)` → BOOLEAN | genau in diesem Bild gedrückt |
| `JOYSTICK_RELEASED(idx, btn)` → BOOLEAN | genau in diesem Bild losgelassen |
| `JOYSTICK_ANY_BUTTON()` → INTEGER | zuletzt gedrückter Knopf, `-1` = keiner — für Belegungsdialoge |
| `JOYSTICK_AXIS(idx, axis)` → FLOAT | Stellung einer Analogachse, `-1.0` bis `+1.0` |
| `JOYSTICK_AXIS_COUNT(idx)` → INTEGER | wie viele Achsen hat das Gerät? |
| `JOYSTICK_HAT_X(idx, hat)` / `JOYSTICK_HAT_Y(idx, hat)` → INTEGER | Steuerkreuz als `-1`, `0` oder `+1` je Achse |
| `JOYSTICK_RUMBLE(idx, left, right, duration_s)` | Vibration; die beiden Motoren getrennt (je `0.0`–`1.0`) |
| `JOYSTICK_RUMBLE_MS(idx, left, right, duration_ms)` | dasselbe mit der Dauer in ms (Regel 9) |
| `JOYSTICK_MAPPINGS(sdl_db$)` → INTEGER | Belegungen aus der SDL-GameControllerDB nachladen — damit werden exotische Geräte richtig zugeordnet |

Für die Knöpfe gibt es Konstanten (`JOY_BUTTON_A` … `JOY_BUTTON_Y`, `JOY_DPAD_*`); sie gelten in
`JOYSTICK_BUTTON` wie in `KEYPRESSED`, `KEYHIT`, `KEYRELEASED` und `KEYREPEAT` (dort an
irgendeinem Pad).
Wer lieber mit Aktionsnamen statt Nummern arbeitet, nimmt das Modul
[`input`](module-input.md) — dort heißt es dann `INPUT_BIND("springen", KEY_SPACE,
JOY_BUTTON_A)`.

Analogachsen liefern selten exakt 0. Ein kleiner Totbereich verhindert, dass die
Figur von allein wandert:

```basic
DIM ax AS FLOAT
ax = JOYSTICK_AXIS(0, 0)
IF ABS(ax) < 0.15 THEN ax = 0.0
```

## Touch und Gesten

| Funktion | Zweck |
|---|---|
| `TOUCH_COUNT()` → INTEGER | wie viele Finger liegen auf? |
| `TOUCH_X(i)` / `TOUCH_Y(i)` → FLOAT | Position des `i`-ten Fingers |
| `TOUCH_ID(i)` → INTEGER | Kennung dieses Fingers — bleibt über Bilder hinweg dieselbe, solange er liegen bleibt |
| `GESTURE_GET$()` → STRING | erkannte Geste: `tap`, `doubletap`, `hold`, `drag`, `swipe_left`, `swipe_right`, `swipe_up`, `swipe_down`, `pinch_in`, `pinch_out` — `""` wenn keine — bisher `GESTURE$` |
| `GESTURE_DRAG_X()` / `GESTURE_DRAG_Y()` → FLOAT | Richtung eines Zugs |
| `GESTURE_DRAG_ANGLE()` → FLOAT | sein Winkel in Grad, im Uhrzeigersinn ab „nach rechts“ (nach unten = 90, wie `PIE`) |
| `GESTURE_PINCH_X()` / `GESTURE_PINCH_Y()` → FLOAT | Abstand beim Auf- und Zuziehen |
| `GESTURE_PINCH_ANGLE()` → FLOAT | dessen Winkel, ebenso gezählt |
| `GESTURE_HOLD_TIME()` → FLOAT | wie lange schon gehalten wird (Sekunden) |

`TOUCH_ID` ist der Unterschied zwischen „zwei Finger" und „welcher Finger": Beim
Ziehen mit mehreren wandert der Index `i`, sobald einer abhebt — die Kennung
bleibt. Demo: [examples/149_input_edges.dh](../examples/149_input_edges.dh).
