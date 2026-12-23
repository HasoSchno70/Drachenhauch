# Modul `bt` — Bluetooth Low Energy

BLE-Geräte scannen, verbinden, GATT-Charakteristiken lesen und schreiben. Typischer Anwendungsfall: Sensoren (Heart Rate, Temperatur, Wearables), Maker-Boards mit Nordic-Chip (nRF52, ESP32-BLE), Smart-Plugs.

**Klassisches Bluetooth (RFCOMM/SPP) wird nicht unterstützt** — die zuständige Lib `pybluez` ist seit Jahren unmaintained. BLE deckt heute praktisch alle relevanten Anwendungsfälle ab.

```basic
IMPORT "bt"
```

## Voraussetzung

`bt` steckt nur in einem `dhrt`, der mit den Hardware-Features gebaut ist
(Crate `btleplug`, keine Python-Pakete):

```
python rust/build_runtime.py --hardware
```

Auf Windows funktioniert das mit dem eingebauten BT-Stack ab Win 10 — Bluetooth-Adapter muss aktiv sein.

## Übersicht

| Funktion | Rückgabe | Bedeutung |
|---|---|---|
| `BT_SCAN(timeout_s)` | STRING (multi-line `addr|name|rssi`), 0..300s | nach Geraeten in Reichweite suchen |
| `BT_SCAN_MS(timeout_ms)` | ARRAY OF STRING, je Gerät `addr|name|rssi` | dieselbe Suche, die Dauer in Millisekunden, das Ergebnis als Feld |
| `BT_CONNECT(address$)` | BT_HANDLE | Verbindung zu einem Geraet aufbauen |
| `BT_CLOSE(handle)` | — | Verbindung trennen — bisher `BT_DISCONNECT` |
| `BT_IS_CONNECTED(handle)` | BOOLEAN | steht die Verbindung noch? |
| `BT_SERVICES(handle)` | STRING (multi-line UUIDs) | welche Dienste bietet das Geraet an? |
| `BT_SERVICE_UUIDS(handle)` | ARRAY OF STRING | dieselbe Liste als Feld |
| `BT_CHARACTERISTICS(handle, svc_uuid$)` | STRING (multi-line `uuid|properties`) | welche Merkmale hat ein Dienst -- und was laesst sich damit tun? |
| `BT_CHARACTERISTIC_UUIDS(handle, svc_uuid$)` | ARRAY OF STRING | dieselbe Liste als Feld (je Eintrag `uuid|properties`) |
| `BT_READ(handle, char_uuid$)` | STRING (UTF-8) | Wert eines Merkmals lesen |
| `BT_READ_BYTES(handle, char_uuid$)` | BUFFER | Wert eines Merkmals als BUFFER lesen |
| `BT_WRITE(handle, char_uuid$, payload$)` | — | Wert eines Merkmals schreiben |
| `BT_WRITE_BYTES(handle, char_uuid$, data)` | — | Wert als BUFFER oder Feld aus Zahlen 0..255 schreiben |
| `BT_SUBSCRIBE(handle, char_uuid$)` | — | die Meldungen eines Merkmals bestellen: das Gerät schickt neue Werte von sich aus (`notify` oder `indicate`) |
| `BT_UNSUBSCRIBE(handle, char_uuid$)` | — | sie abbestellen; was schon wartet, bleibt abholbar |
| `BT_NEXT(handle)` | BOOLEAN | die nächste Meldung holen; FALSE, wenn keine wartet |
| `BT_MESSAGE_UUID$(handle)` | STRING | von welchem Merkmal die geholte Meldung kommt (klein geschrieben) |
| `BT_MESSAGE_BYTES(handle)` | BUFFER | ihr Wert als BUFFER |
| `BT_MESSAGE$(handle)` | STRING (UTF-8) | ihr Wert als Text |
| `BT_PENDING(handle)` | INTEGER | wie viele Meldungen warten |

## Async/Sync

`btleplug` ist asynchron. Das Modul treibt es ueber eine interne tokio-Runtime und reicht jeden Aufruf synchron durch — der Drachenhauch-VM blockiert pro Aufruf bis zur Antwort. Du musst dich nicht um Coroutinen oder `await` kümmern.

Alle Calls ausser `BT_SCAN` (das sein eigenes, von dir gewähltes Zeitfenster hat) haben ein internes 10-Sekunden-Timeout — ist ein Gerät ausser Reichweite oder antwortet nicht, scheitert `BT_CONNECT`/`BT_READ`/`BT_WRITE`/`BT_SERVICES`/`BT_CHARACTERISTICS` nach spätestens 10s mit einer fangbaren Fehlermeldung, statt den Game-Loop unbegrenzt einzufrieren.

## Bytes ↔ STRING

GATT-Werte sind Roh-Bytes: `BT_READ_BYTES` liefert sie als BUFFER.
`BT_READ`/`BT_WRITE` nehmen Text als UTF-8 wie das USB-Modul (Regel 13; bis
2026.54 latin-1).

```basic
DIM roh AS BUFFER
roh = BT_READ_BYTES(dev, "00002a19-0000-1000-8000-00805f9b34fb")  ' Battery Level
PRINT "Akku: ", BUFFER_GET(roh, 0), "%"
```

## Beispiel — Scan

```basic
IMPORT "bt"

PRINT "Scanne 5 Sekunden ..."
DIM gefunden AS STRING
gefunden = BT_SCAN(5.0)

DIM zeilen AS ARRAY OF STRING
zeilen = SPLIT$(gefunden, CHR$(10))
DIM i AS INTEGER
FOR i = 0 TO LEN(zeilen) - 1
    PRINT "  ", zeilen[i]
NEXT
```

Beispiel-Ausgabe:

```
AA:BB:CC:DD:EE:FF|My Heart Rate|-67
11:22:33:44:55:66|ESP32-Sensor|-71
```

## Beispiel — verbinden, Characteristic lesen

```basic
IMPORT "bt"

DIM dev AS BT_HANDLE
dev = BT_CONNECT("AA:BB:CC:DD:EE:FF")

' Welche Services hat das Geraet?
PRINT BT_SERVICES(dev)

' Characteristics eines bestimmten Services
PRINT BT_CHARACTERISTICS(dev, "0000180f-0000-1000-8000-00805f9b34fb")

' Battery Level lesen (Standard-UUID 2A19)
DIM lvl AS STRING
lvl = BT_READ(dev, "00002a19-0000-1000-8000-00805f9b34fb")
PRINT "Akku: ", ASC(lvl), "%"

BT_DISCONNECT(dev)
```

## Beispiel — Meldungen empfangen

Viele Geräte schicken neue Werte von sich aus, ein Pulsgurt etwa jede Sekunde; sein Messwert lässt sich gar nicht lesen, nur bestellen. Ob ein Merkmal meldet, steht in `BT_CHARACTERISTICS` als `notify` oder `indicate`.

```basic
IMPORT "bt"
CONST PULS = "00002a37-0000-1000-8000-00805f9b34fb"
DIM gurt AS BT_HANDLE
PRINT BT_SCAN(5)
gurt = BT_CONNECT("AA:BB:CC:DD:EE:FF")
BT_SUBSCRIBE(gurt, PULS)
WHILE BT_IS_CONNECTED(gurt)
    WHILE BT_NEXT(gurt)
        DIM b AS BUFFER
        b = BT_MESSAGE_BYTES(gurt)
        PRINT "Puls: "; BUFFER_GET(b, 1)
    WEND
    SLEEP(50)
WEND
```

Gesammelt wird im Hintergrund, `BT_NEXT` wartet nie. Bis zu 1024 ungelesene Meldungen bleiben liegen, danach fällt die älteste. `BT_CLOSE` beendet das Sammeln; nach einem Abriss und neuem `BT_CONNECT` bestellt man neu.

## Standard-UUIDs

BLE definiert Service- und Charakteristik-UUIDs als 128-bit-Werte. Standardisierte Profile haben einen 16-bit-Kurzwert (z.B. `2A19` für Battery Level), der auf die Form `0000XXXX-0000-1000-8000-00805f9b34fb` expandiert wird. Einige nützliche:

| UUID | Bedeutung |
|---|---|
| `0000180f-0000-1000-8000-00805f9b34fb` | Battery Service |
| `00002a19-0000-1000-8000-00805f9b34fb` | Battery Level (1 Byte 0..100) |
| `0000180d-0000-1000-8000-00805f9b34fb` | Heart Rate Service |
| `00002a37-0000-1000-8000-00805f9b34fb` | Heart Rate Measurement |
| `0000180a-0000-1000-8000-00805f9b34fb` | Device Information |

Für proprietäre Geräte stehen die UUIDs im Hersteller-Datenblatt.

## Fehlerbehandlung

Alle Operationen werfen `DHRuntimeError` mit aussagekräftiger Meldung. Typische Ursachen: Gerät außer Reichweite, BT-Adapter aus, falsche UUID, Charakteristik unterstützt die angeforderte Operation nicht.

```basic
TRY
    DIM dev AS BT_HANDLE
    dev = BT_CONNECT("AA:BB:CC:DD:EE:FF")
CATCH e
    PRINT "BLE-Verbindung fehlgeschlagen: ", e
END TRY
```

## Komplettes Beispiel

Siehe [examples/38_bt.dh](../examples/38_bt.dh).

## In der nativen Runtime (dhrt)

`bt` laeuft nativ mit dem Cargo-Feature `bt` (Crate `btleplug`; async wird ueber eine interne tokio-Runtime synchron getrieben). Text als UTF-8, Bytes über die `_BYTES`-Befehle. **Hinweis:** `BT_CONNECT(addr$)` braucht eine vorher per `BT_SCAN` gesehene Adresse. `BT_SCAN` validiert `timeout_sek` streng (endliche Zahl 0..300) — ein NaN/Infinity-Wert (z.B. aus einer Rechenkette wie `POW(10,1000)`) wirft einen sauberen Fehler statt die Runtime abstuerzen zu lassen. Bauen: `python rust/build_runtime.py --hardware`. Zieht schwere Abhaengigkeiten (tokio/btleplug/windows) — daher nicht im Standard-Dev-Build.
