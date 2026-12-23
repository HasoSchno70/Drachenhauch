# Modul `serial`

Serielle Kommunikation über RS-232 / USB-COM. Typischer Anwendungsfall: Daten von einem Arduino, ESP32 oder einem anderen Mikrocontroller lesen und schreiben.

```basic
IMPORT "serial"
```

## Voraussetzung

`serial` steckt nur in einem `dhrt`, der mit den Hardware-Features gebaut ist
(Crate `serialport`, keine Python-Pakete):

```
python rust/build_runtime.py --hardware
```

Fehlt das Feature, meldet der erste Aufruf einer `SERIAL_*`-Funktion, dass es sie in dieser Laufzeit nicht gibt (`SERIAL_PORTS: gibt es in dieser Laufzeit nicht (ohne seriell gebaut)`).
Ein Programm, das auch ohne die Schnittstelle auskommt, schreibt
`IMPORT "serial" OPTIONAL` und fragt vorher `MODULE_AVAILABLE("serial")` --
dann warnt ein Bau ohne das Feature nicht schon beim Start (siehe
[Sprache](sprache.md#wahlweise-import-modul-optional)).

Zum Ausprobieren ohne eigenes Programm hat die IDE einen **seriellen
Monitor** mit Kurve (Ansicht → Serieller Monitor, Alt+4, siehe
[IDE](ide.md)).

## Übersicht

| Funktion | Rückgabe | Bedeutung |
|---|---|---|
| `SERIAL_PORTS()` | STRING (komma-getrennte Liste verfügbarer Ports) | welche seriellen Anschluesse gibt es? |
| `SERIAL_DEVICES()` | ARRAY OF STRING | die Ports als Feld (`SERIAL_PORTS` liefert einen Text mit ", ") |
| `SERIAL_PORT_ID$(port$)` | STRING | welches Gerät an dem Port hängt, als Hersteller- und Gerätekennung `"2341:8054"` (leer, wenn er nicht am USB hängt oder es ihn nicht gibt) |
| `SERIAL_PORT_PRODUCT$(port$)` | STRING | wie das Gerät sich selbst nennt, etwa `"Arduino MKR WiFi 1010"` (leer, wenn nichts bekannt ist) |
| `SERIAL_PORT_SERIAL$(port$)` | STRING | seine Seriennummer — unterscheidet zwei gleiche Boards (leer, wenn es keine meldet) |
| `SERIAL_OPEN(port$, baud)` | SERIAL_HANDLE | Anschluss oeffnen (`baud` muss zur Gegenstelle passen) |
| `SERIAL_CLOSE(handle)` | — | Anschluss schliessen |
| `SERIAL_IS_OPEN(handle)` | BOOLEAN | steht die Verbindung noch? |
| `SERIAL_WRITE(handle, s$)` | INTEGER (geschriebene Bytes) | Text senden, vollständig; der Aufruf dauert so lange, wie die Leitung braucht |
| `SERIAL_WRITE_BYTES(handle, data)` | INTEGER (geschriebene Bytes) | Bytes senden, wie sie sind, vollständig: ein BUFFER oder ein Feld aus Zahlen 0..255 (`SERIAL_WRITE` schickt Text als UTF-8) |
| `SERIAL_READ(handle, n)` | STRING (bis zu n Bytes, max. 64 MiB) | bis zu n Bytes lesen |
| `SERIAL_READ_BYTES(handle, n)` | BUFFER (bis zu n Bytes) | Bytes lesen, wie sie kommen (`SERIAL_READ` dekodiert UTF-8 und macht aus 0xFF ein Ersatzzeichen) |
| `SERIAL_READLINE(handle)` | STRING (ohne Zeilenende) | eine Zeile lesen -- bis zum Zeilenumbruch oder bis der Timeout greift; das `\n` und ein `\r` davor fallen weg wie bei `READLINE` (bis 2026.54 kam die Zeile mit `\r\n`) |
| `SERIAL_AVAILABLE(handle)` | INTEGER (wartende Bytes im Eingangspuffer) | wie viel liegt bereit? (ohne zu warten) |
| `SERIAL_FLUSH(handle)` | — (Eingangs- und Ausgangspuffer leeren) | Puffer verwerfen |
| `SERIAL_TIMEOUT(handle, seconds)` | — (Read-Timeout setzen, Default 1.0 s) | wie lange ein Lesen hoechstens wartet |
| `SERIAL_SET_TIMEOUT(handle, ms)` | — | dieselbe Lesefrist in Millisekunden — wie jede Frist; `SERIAL_TIMEOUT` zählt Sekunden |
| `SERIAL_SET_DTR(handle, on)` | — | die Steuerleitung DTR an oder aus (`SERIAL_OPEN` schaltet sie an) |
| `SERIAL_GET_DTR(handle)` | BOOLEAN | was `SERIAL_SET_DTR` zuletzt gesetzt hat |
| `SERIAL_SET_RTS(handle, on)` | — | die Steuerleitung RTS an oder aus (`SERIAL_OPEN` schaltet sie an) |
| `SERIAL_GET_RTS(handle)` | BOOLEAN | was `SERIAL_SET_RTS` zuletzt gesetzt hat |

## Welches Board hängt woran?

`COM3` sagt nicht, was dahinter steckt, und die Nummer wechselt mit der
Buchse. Drei Befehle fragen das Gerät, ohne den Port zu öffnen:

```basic
IMPORT "serial"
DIM p AS STRING
FOR EACH p IN SERIAL_DEVICES()
    PRINT p; "  "; SERIAL_PORT_ID$(p); "  "; SERIAL_PORT_PRODUCT$(p)
NEXT
```

```
COM1    
COM3  2341:8054  Arduino MKR WiFi 1010
```

Die vier Ziffern vor dem Doppelpunkt nennen den Hersteller (`2341` ist
Arduino), die dahinter das Gerät. Ein Klon mit einem fremden USB-Baustein
meldet dessen Namen (`1A86:7523`, „USB Serial“). Ein eingebauter Anschluss
wie `COM1` liefert drei leere Texte, ein Port, den es nicht gibt, ebenso.

## Große Daten senden

`SERIAL_WRITE` und `SERIAL_WRITE_BYTES` schicken alles, was man ihnen gibt,
und warten so lange: 50000 Bytes brauchen bei 9600 Baud rund 52 Sekunden.
Wer dabei zeichnen will, schickt kleine Stücke, eines je Bild. Geht eine
Sekunde lang gar nichts voran (Kabel ab, Gegenstelle hält an), hören sie
auf; der Rückgabewert sagt, wie viele Bytes hinausgingen. Bis 2026.62 endete
ein Aufruf mit der Lesefrist aus `SERIAL_TIMEOUT`, und der Rest fehlte.

## Steuerleitungen DTR und RTS

`SERIAL_OPEN` schaltet DTR und RTS an, auf jedem System, wie pyserial und
der serielle Monitor der Arduino IDE. Boards mit eigenem USB-Anschluss
(UNO R4, Leonardo, Micro, ESP32-S3, Raspberry Pi Pico) schicken dem Rechner
erst etwas, wenn DTR an ist. Bis 2026.62 blieb DTR unter Windows aus: Das
Senden ging, Antworten kamen keine. Ein klassischer UNO (R3, Nano) startet
beim Öffnen neu und braucht danach etwa zwei Sekunden, bevor sein Sketch
zuhört.

Von Hand lassen sich beide Leitungen mit `SERIAL_SET_DTR` und
`SERIAL_SET_RTS` schalten, etwa um ein Board neu zu starten:

```basic
IMPORT "serial"
DIM port AS SERIAL_HANDLE
port = SERIAL_OPEN("COM3", 115200)
SERIAL_SET_DTR(port, FALSE)
SLEEP(100)
SERIAL_SET_DTR(port, TRUE)
PRINT SERIAL_GET_DTR(port)
```

## Bytes ↔ STRING

`SERIAL_READ` und `SERIAL_READLINE` dekodieren als UTF-8 mit Replace-Strategie für nicht-dekodierbare Bytes. Für reine Text-Protokolle (Arduino-Serial-Print, NMEA, AT-Befehle) reicht das. Ein Binär-Protokoll liest und schreibt man mit `SERIAL_READ_BYTES` und `SERIAL_WRITE_BYTES` als BUFFER (`BUFFER_GET` & Co.) -- über `MID$`/`ASC` geht es nicht, ein Byte 0xFF ist dort schon zum Ersatzzeichen geworden.

`SERIAL_READ` haelt ein Mehrbyte-UTF-8-Zeichen (Umlaut/Sonderzeichen), das genau an einer Lesegrenze zerschnitten ankommt, korrekt bis zum naechsten `SERIAL_READ`-Aufruf zurueck, statt es als `�` anzuzeigen. `n` ist auf 64 MiB pro Aufruf begrenzt — ein versehentlich riesiges `n` (z.B. vertauscht mit einem anderen Parameter) wirft einen klaren Fehler statt eine Riesenallokation auszuloesen. `SERIAL_READLINE` dekodiert dagegen pro Aufruf einmalig lossy (kein Zwischenspeichern ueber Timeouts hinweg).

`SERIAL_WRITE` kodiert den STRING als UTF-8 — pure-ASCII-Bytes (0..127) gehen 1:1 raus, Sonderzeichen werden zu Mehr-Byte-UTF-8-Sequenzen.

## Beispiel — Arduino mit Echo-Loop

```basic
IMPORT "serial"

' Verfuegbare Ports auflisten
PRINT "Ports: ", SERIAL_PORTS()

DIM port AS SERIAL_HANDLE
port = SERIAL_OPEN("COM3", 9600)
SERIAL_TIMEOUT(port, 2.0)

' Befehl senden, Antwort lesen
SERIAL_WRITE(port, "LED ON" + CHR$(10))
PRINT "Antwort: ", SERIAL_READLINE(port)

SERIAL_CLOSE(port)
```

## Polling-Loop ohne Blockieren

`SERIAL_AVAILABLE` zeigt, wie viele Bytes ohne Warten gelesen werden können. Damit lässt sich eine Game-Loop realisieren, die nur dann liest, wenn Daten anliegen:

```basic
WHILE NOT QUITREQUESTED()
    IF SERIAL_AVAILABLE(port) > 0 THEN
        DIM zeile AS STRING
        zeile = SERIAL_READLINE(port)
        PRINT "Sensor: ", TRIM$(zeile)
    END IF
    SLEEP(16)
WEND
```

## Fehlerbehandlung

`SERIAL_OPEN` wirft, wenn der Port nicht existiert oder belegt ist. Mit `TRY/CATCH` abfangen:

```basic
TRY
    DIM port AS SERIAL_HANDLE
    port = SERIAL_OPEN("COM_NICHT_DA", 9600)
CATCH e
    PRINT "Konnte Port nicht oeffnen: ", e
END TRY
```

`SERIAL_CLOSE` ist idempotent — doppeltes Schließen wirft nicht.

Schreib- und Lesefehler nach dem Schließen werfen eine deutliche „Port wurde bereits geschlossen"-Meldung.

## Komplettes Beispiel

Siehe [examples/35_serial.dh](../examples/35_serial.dh).

## In der nativen Runtime (dhrt)

`serial` laeuft nativ mit dem Cargo-Feature `serial` (Crate `serialport` — **kein** `pyserial` noetig). Bauen: `python rust/build_runtime.py --hardware`. Fehlt das Feature, meldet jeder Befehl „gibt es in dieser Laufzeit nicht (ohne seriell gebaut)“.
