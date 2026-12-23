# Module `serial`

Serial communication over RS-232 / USB COM. Typical use case: reading and writing data from an Arduino, ESP32 or another microcontroller.

```basic
IMPORT "serial"
```

## Requirement

`serial` is only included in a `dhrt` built with the hardware features
(crate `serialport`, no Python packages):

```
python rust/build_runtime.py --hardware
```

If the feature is missing, the first call to a `SERIAL_*` function reports that it does not exist in this runtime (`SERIAL_PORTS: gibt es in dieser Laufzeit nicht (ohne seriell gebaut)`).
A program that also manages without the port writes
`IMPORT "serial" OPTIONAL` and asks `MODULE_AVAILABLE("serial")` first --
then a build without the feature does not warn right at the start (see
[Language](sprache.md#optional-import-modul-optional)).

To try things out without a program of your own, the IDE has a **serial
monitor** with a plot (View → Serial monitor, Alt+4, see [IDE](ide.md)).

## Overview

| Function | Returns | Meaning |
|---|---|---|
| `SERIAL_PORTS()` | STRING (comma-separated list of available ports) | which serial ports are there? |
| `SERIAL_DEVICES()` | ARRAY OF STRING | the ports as an array (`SERIAL_PORTS` returns a text with ", ") |
| `SERIAL_PORT_ID$(port$)` | STRING | which device is on the port, as vendor and product ID `"2341:8054"` (empty if it is not on USB or does not exist) |
| `SERIAL_PORT_PRODUCT$(port$)` | STRING | what the device calls itself, such as `"Arduino MKR WiFi 1010"` (empty if nothing is known) |
| `SERIAL_PORT_SERIAL$(port$)` | STRING | its serial number — tells two identical boards apart (empty if it reports none) |
| `SERIAL_OPEN(port$, baud)` | SERIAL_HANDLE | open a port (`baud` must match the other side) |
| `SERIAL_CLOSE(handle)` | — | close the port |
| `SERIAL_IS_OPEN(handle)` | BOOLEAN | is the connection still up? |
| `SERIAL_WRITE(handle, s$)` | INTEGER (bytes written) | send text, all of it; the call takes as long as the line needs |
| `SERIAL_WRITE_BYTES(handle, data)` | INTEGER (bytes written) | send bytes as they are, all of them: a BUFFER or an array of numbers 0..255 (`SERIAL_WRITE` sends text as UTF-8) |
| `SERIAL_READ(handle, n)` | STRING (up to n bytes, max. 64 MiB) | read up to n bytes |
| `SERIAL_READ_BYTES(handle, n)` | BUFFER (up to n bytes) | read bytes as they come (`SERIAL_READ` decodes UTF-8 and turns 0xFF into a replacement character) |
| `SERIAL_READLINE(handle)` | STRING (without the line end) | read a line -- up to the line break or until the timeout kicks in; the `\n` and one `\r` before it are dropped as with `READLINE` (until 2026.54 the line came with `\r\n`) |
| `SERIAL_AVAILABLE(handle)` | INTEGER (bytes waiting in the input buffer) | how much is ready? (without waiting) |
| `SERIAL_FLUSH(handle)` | — (clear input and output buffers) | discard buffers |
| `SERIAL_TIMEOUT(handle, seconds)` | — (set the read timeout, default 1.0 s) | how long a read waits at most |
| `SERIAL_SET_TIMEOUT(handle, ms)` | — | the same read limit in milliseconds — like every time limit; `SERIAL_TIMEOUT` counts seconds |
| `SERIAL_SET_DTR(handle, on)` | — | switch the DTR control line on or off (`SERIAL_OPEN` switches it on) |
| `SERIAL_GET_DTR(handle)` | BOOLEAN | what `SERIAL_SET_DTR` set last |
| `SERIAL_SET_RTS(handle, on)` | — | switch the RTS control line on or off (`SERIAL_OPEN` switches it on) |
| `SERIAL_GET_RTS(handle)` | BOOLEAN | what `SERIAL_SET_RTS` set last |

## Which board is on which port?

`COM3` does not say what is behind it, and the number changes with the
socket. Three commands ask the device without opening the port:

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

The four digits before the colon name the vendor (`2341` is Arduino), those
after it the device. A clone with someone else's USB chip reports that chip's
name (`1A86:7523`, "USB Serial"). A built-in port such as `COM1` returns three
empty texts, and so does a port that does not exist.

## Sending large data

`SERIAL_WRITE` and `SERIAL_WRITE_BYTES` send everything they are given and
wait that long: 50000 bytes take about 52 seconds at 9600 baud. To keep
drawing meanwhile, send small pieces, one per frame. If nothing at all moves
for one second (cable unplugged, the other side holds), they stop; the return
value says how many bytes went out. Up to 2026.62 a call ended with the read
limit from `SERIAL_TIMEOUT`, and the rest was missing.

## Control lines DTR and RTS

`SERIAL_OPEN` switches DTR and RTS on, on every system, like pyserial and
the serial monitor of the Arduino IDE. Boards with their own USB port
(UNO R4, Leonardo, Micro, ESP32-S3, Raspberry Pi Pico) only send anything to
the computer once DTR is on. Up to 2026.62 DTR stayed off on Windows:
sending worked, but no replies came back. A classic UNO (R3, Nano) restarts
when the port opens and needs about two seconds before its sketch listens.

You can switch both lines by hand with `SERIAL_SET_DTR` and
`SERIAL_SET_RTS`, for example to restart a board:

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

`SERIAL_READ` and `SERIAL_READLINE` decode as UTF-8 with a replace strategy for undecodable bytes. For pure text protocols (Arduino serial print, NMEA, AT commands) that is enough. A binary protocol is read and written with `SERIAL_READ_BYTES` and `SERIAL_WRITE_BYTES` as a BUFFER (`BUFFER_GET` & co.) -- it does not work via `MID$`/`ASC`, there a byte 0xFF has already become a replacement character.

`SERIAL_READ` correctly holds back a multi-byte UTF-8 character (umlaut/special character) that arrives split exactly at a read boundary until the next `SERIAL_READ` call, instead of displaying it as `�`. `n` is limited to 64 MiB per call — an accidentally huge `n` (e.g. swapped with another parameter) throws a clear error instead of triggering a huge allocation. `SERIAL_READLINE`, by contrast, decodes lossily once per call (no buffering across timeouts).

`SERIAL_WRITE` encodes the STRING as UTF-8 — pure ASCII bytes (0..127) go out 1:1, special characters become multi-byte UTF-8 sequences.

## Example — Arduino with an echo loop

```basic
IMPORT "serial"

' List available ports
PRINT "Ports: ", SERIAL_PORTS()

DIM port AS SERIAL_HANDLE
port = SERIAL_OPEN("COM3", 9600)
SERIAL_TIMEOUT(port, 2.0)

' Send a command, read the answer
SERIAL_WRITE(port, "LED ON" + CHR$(10))
PRINT "Antwort: ", SERIAL_READLINE(port)

SERIAL_CLOSE(port)
```

## Polling loop without blocking

`SERIAL_AVAILABLE` shows how many bytes can be read without waiting. That lets you build a game loop that only reads when data is there:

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

## Error handling

`SERIAL_OPEN` throws if the port does not exist or is in use. Catch it with `TRY/CATCH`:

```basic
TRY
    DIM port AS SERIAL_HANDLE
    port = SERIAL_OPEN("COM_NICHT_DA", 9600)
CATCH e
    PRINT "Konnte Port nicht oeffnen: ", e
END TRY
```

`SERIAL_CLOSE` is idempotent — closing twice does not throw.

Write and read errors after closing throw a clear "port has already been closed" message („Port wurde bereits geschlossen").

## Complete example

See [examples/35_serial.dh](../../examples/35_serial.dh).

## In the native runtime (dhrt)

`serial` runs natively with the Cargo feature `serial` (crate `serialport` — **no** `pyserial` needed). Build: `python rust/build_runtime.py --hardware`. If the feature is missing, every command reports "does not exist in this runtime (built without serial)".
