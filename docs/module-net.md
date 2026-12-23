# Modul `net`

TCP- und UDP-Netzwerk, nativ in `dhrt` ueber Rusts `std::net` (keine zusaetzliche Crate). Cross-Platform, **non-blocking** als Default — passt zu Game-Loops, in denen jeder Frame in <16 ms zurueckkehren muss. Text geht als UTF-8 hinaus; rohe Bytes gehen als `BUFFER` (TCP und UDP).

```basic
IMPORT "net"
```

## Übersicht

### TCP

| Funktion | Rueckgabe | Wirkung |
|---|---|---|
| `NET_TCP_LISTEN(port [, bind_addr$])` | NET_LISTENER | Server-Socket auf Port (0 = OS waehlt freien). `bind_addr$` optional, Default alle IPv4-Interfaces; `"::"` bindet stattdessen IPv6 |
| `NET_LISTENER_PORT(lst)` | INTEGER | tatsaechlicher Port (nach LISTEN 0) |
| `NET_TCP_ACCEPT(lst)` | NET_SOCKET \| NIL | non-blocking: NIL wenn niemand verbindet |
| `NET_TCP_CONNECT(host, port)` | NET_SOCKET | Client-Verbindung (5s DNS-Timeout + 5s Connect-Timeout) |
| `NET_SEND(sock, text_or_buffer)` | INTEGER | gesendete Bytes; statt Text geht auch ein `BUFFER` (rohe Bytes) |
| `NET_RECV(sock, max_bytes)` | STRING | leer wenn nichts da (non-blocking) |
| `NET_RECV_BYTES(sock, max_bytes)` | BUFFER | rohe Bytes ohne UTF-8-Dekodierung, leer wenn nichts da -- fuer Binaerprotokolle |
| `NET_PEER_ADDR(sock)` | STRING | die Gegenstelle: bei einem angenommenen Client dessen IP, bei `NET_CONNECT` der Name, wie er dort stand |
| `NET_PEER_PORT(sock)` | INTEGER | Remote-Port |
| `NET_IS_CONNECTED(sock)` | BOOLEAN | FALSE sobald die Gegenseite geschlossen hat, hart abgebrochen ist oder ein Recv/Send fehlgeschlagen ist |
| `NET_SET_TIMEOUT(sock, ms)` | — | `0` = non-blocking (Vorgabe), `> 0` = Timeout in ms, `< 0` = vollblockierend |
| `NET_SET_CONNECT_TIMEOUT(ms)` | — | die Frist für den **Aufbau** jeder Verbindung (NET, WebSocket, MQTT, SMTP, Modbus, Firmata, Datenbank-Server), Vorgabe 5000; `-1` = ohne Frist |
| `NET_GET_CONNECT_TIMEOUT()` | INTEGER | die eingestellte Frist in ms |
| `NET_CLOSE(sock)` | — | Socket schliessen |
| `NET_LISTENER_CLOSE(lst)` | — | Listener schliessen — bisher `NET_CLOSE_LISTENER` |

### Eigene Adresse

| Funktion | Rueckgabe | Wirkung |
|---|---|---|
| `NET_LOCAL_IP$()` | STRING | die Adresse, unter der andere im eigenen Netz diesen Rechner erreichen, etwa `"192.168.0.7"`; leer ohne Netz |
| `NET_LOCAL_IPS()` | ARRAY OF STRING | alle Adressen, IPv4 zuerst — ein Rechner mit Kabel und WLAN hat mehrere |

```basic
IMPORT "net"
DIM l AS NET_LISTENER
l = NET_TCP_LISTEN(4711)
PRINT "Verbinde dich mit "; NET_LOCAL_IP$(); " Port 4711"
```

`NET_LOCAL_IP$` nimmt die Adresse des Netzes, über das der Rechner hinausgeht, und sendet dafür nichts. In `NET_LOCAL_IPS` stehen auch Netze, die nur auf dem Rechner bestehen (WSL, VirtualBox, VPN); `127.0.0.1` und die Notadressen `169.254.*` und `fe80::*` fehlen. Es ist die Adresse im Heimnetz, nicht die im Internet: die kennt nur der Router.

### UDP

| Funktion | Rueckgabe | Wirkung |
|---|---|---|
| `NET_UDP_BIND(port [, bind_addr$])` | NET_UDP | UDP-Socket auf Port binden. `bind_addr$` optional, Default alle IPv4-Interfaces; `"::"` bindet stattdessen IPv6 |
| `NET_UDP_OPEN()` | NET_UDP | UDP-Socket ohne Bind (nur Senden) |
| `NET_UDP_PORT(sock)` | INTEGER | gebundener Port (0 wenn OPEN) |
| `NET_UDP_SEND(sock, host, port, text_or_buffer)` | INTEGER | gesendete Bytes; statt Text geht auch ein `BUFFER` (rohe Bytes) |
| `NET_UDP_RECV(sock, max_bytes)` | STRING | leer wenn nichts da |
| `NET_UDP_RECV_BYTES(sock, max_bytes)` | BUFFER | ein Datagramm als rohe Bytes, leer wenn nichts da -- fuer Spielstaende und Binaerprotokolle |
| `NET_UDP_LAST_FROM(sock)` | STRING `"host:port"` | Absender des letzten RECV (leer vor dem ersten RECV) |
| `NET_UDP_LAST_HOST$(sock)` | STRING | nur die Adresse des Absenders (`"::1"` statt `"::1:5000"`) |
| `NET_UDP_LAST_PORT(sock)` | INTEGER | nur sein Port |
| `NET_UDP_SET_TIMEOUT(sock, ms)` | — | wie oben: `0` = non-blocking, `> 0` = Timeout, `< 0` = vollblockierend |
| `NET_UDP_CLOSE(sock)` | — | Socket schliessen |

## Konzept

- **TCP** — verbindungsorientiert, garantierte Reihenfolge, keine verlorenen Pakete. Klassisch fuer Chat, Turn-Based, Lobby-Protokolle.
- **UDP** — verbindungslos, Pakete koennen verloren gehen oder verzaehlt ankommen. Klassisch fuer Real-Time (Position-Updates in Action-Spielen).

Alle Sockets sind **non-blocking by default** — RECV / ACCEPT liefern sofort leer/NIL zurueck wenn nichts da ist. So friert dein Game-Loop nicht ein.

Beim `NET_TCP_CONNECT` gibt es einen einmaligen 5-Sekunden-Connect-Timeout (blocking), damit "Server nicht erreichbar" innerhalb endlicher Zeit fehlschlaegt. Danach geht der Socket auf non-blocking. Die vorgelagerte DNS-Aufloesung von `host` hat ebenfalls ein eigenes 5-Sekunden-Timeout — ein haengender/langsamer DNS-Server kann den Game-Loop damit nicht unbegrenzt blockieren.

## TCP-Echo-Server

```basic
IMPORT "net"

DIM lst AS NET_LISTENER
lst = NET_TCP_LISTEN(7000)
PRINT "Server auf Port 7000"

DIM clients AS ARRAY OF NET_SOCKET
DIM running AS BOOLEAN
running = TRUE
WHILE running
    ' Neue Verbindungen annehmen
    DIM new_client AS NET_SOCKET
    new_client = NET_TCP_ACCEPT(lst)
    IF new_client <> NIL THEN
        PRINT "Neuer Client von ", NET_PEER_ADDR(new_client)
        ' ... in client-Liste pushen
    END IF

    ' Alle Clients pollen
    ' ... fuer jeden Client:
    '   nachricht = NET_RECV(client, 1024)
    '   IF LEN(data) > 0 THEN
    '       NET_SEND(client, "Echo: " + data)
    '   END IF

    SLEEP(16)
WEND
NET_CLOSE_LISTENER(lst)
```

## TCP-Client

```basic
IMPORT "net"

DIM sock AS NET_SOCKET
sock = NET_TCP_CONNECT("127.0.0.1", 7000)

NET_SEND(sock, "Hallo Server")

DIM answer AS STRING
DIM waited AS INTEGER
waited = 0
WHILE answer = "" AND waited < 2000
    answer = NET_RECV(sock, 1024)
    SLEEP(50)
    waited = waited + 50
WEND
PRINT "Antwort:", answer

NET_CLOSE(sock)
```

## UDP-Game-Update (Position-Sync)

```basic
IMPORT "net"

' --- Server ---
DIM srv AS NET_UDP
srv = NET_UDP_BIND(6000)

WHILE running
    DIM msg AS STRING
    msg = NET_UDP_RECV(srv, 256)
    IF LEN(msg) > 0 THEN
        DIM peer AS STRING
        peer = NET_UDP_LAST_FROM(srv)      ' z.B. "127.0.0.1:63332"
        PRINT "Update von "; peer; ": "; msg
    END IF
    SLEEP(16)
WEND

' --- Client ---
DIM cli AS NET_UDP
cli = NET_UDP_OPEN()                ' nicht gebunden (nur Senden)

WHILE running
    NET_UDP_SEND(cli, "192.168.1.10", 6000,
                 "POS " + STR$(player_x) + " " + STR$(player_y))
    SLEEP(16)
WEND
```

## Non-blocking vs. Blocking

Default: alle Sockets sind non-blocking. RECV/ACCEPT liefern sofort leer/NIL wenn nichts da ist.

`NET_SET_TIMEOUT(sock, ms)` kennt **drei** Faelle — und `0` ist nicht der,
den man vermutet:

| `ms` | Wirkung |
|---|---|
| `0` | **non-blocking** — das ist die Vorgabe; RECV kehrt sofort zurueck |
| `> 0` | Timeout: RECV wartet hoechstens so lange |
| `< 0` | vollblockierend: RECV wartet, bis Daten kommen. Friert den Frame ein |

```basic
NET_SET_TIMEOUT(sock, 2000)         ' hoechstens 2s warten
DIM answer AS STRING
answer = NET_RECV(sock, 1024)
IF answer = "" THEN
    PRINT "nichts gekommen"         ' Timeout ist KEIN Fehler
END IF
```

> **Ein Timeout wirft nicht.** Er liefert einen Leerstring — genau wie
> „gerade nichts da" im non-blocking Betrieb. Wer die beiden Faelle
> unterscheiden muss, misst die Zeit oder fragt `NET_IS_CONNECTED`.
> (Gemessen: `NET_SET_TIMEOUT(s, 400)` kehrt nach 403 ms mit `""` zurueck,
> ohne Fehler.)

## Verbindungsabbruch erkennen

Ein sauber geschlossener TCP-Socket liefert bei `NET_RECV` einfach weiterhin
`""` zurueck — genau wie "gerade nichts da" im non-blocking Betrieb. Ohne
weitere Pruefung merkt eine Warteschleife also nie, dass die Gegenseite weg
ist. `NET_IS_CONNECTED(sock)` unterscheidet die beiden Faelle:

```basic
DIM nachricht AS STRING
WHILE NET_IS_CONNECTED(client)
    nachricht = NET_RECV(client, 1024)
    IF LEN(nachricht) > 0 THEN ProcessMessage(nachricht)
    SLEEP(16)
WEND
PRINT "Verbindung getrennt"
```

`NET_IS_CONNECTED` wird `FALSE`, sobald entweder die Gegenseite die
Verbindung sauber geschlossen hat (TCP-FIN) oder ein `NET_RECV`/`NET_SEND`
mit einem echten Fehler (nicht nur "gerade nichts da") fehlgeschlagen ist.

**Bricht die Gegenseite hart ab** (Programm beendet, ohne zu lesen, Absturz,
Kabel gezogen), ist das kein Laufzeitfehler: `NET_RECV` liefert `""`,
`NET_RECV_BYTES` einen leeren Puffer, `NET_SEND` 0, und `NET_IS_CONNECTED`
wird `FALSE`. Bis 2026-10-11 warfen `NET_RECV` und `NET_SEND` hier „Eine
vorhandene Verbindung wurde vom Remotehost geschlossen" -- ein Spielwirt
starb, sobald sein Gast das Fenster schloss.

Bei **UDP** gibt es keine Verbindung: ein Datagramm an einen Port, an dem
niemand mehr lauscht, verschwindet einfach. Windows meldet so etwas zwar
beim naechsten Lesen; `NET_UDP_RECV` liest dann weiter, statt abzubrechen.
Ob der andere noch da ist, sagt bei UDP nur, ob noch Pakete kommen -- wer
das wissen muss, zaehlt die Zeit seit dem letzten Paket.

**`NET_CLOSE` schliesst nachlaufend:** es beendet sofort die eigene
Richtung (die Gegenseite liest danach das Ende), liest aber im Hintergrund
noch hoechstens zwei Sekunden lang, was die Gegenseite schickt, bis sie
selbst schliesst. Kommt an einem ganz geschlossenen Socket noch etwas an,
bricht das Betriebssystem hart ab -- und die Gegenseite verwirft, was man
ihr gerade noch geschickt hat (gemessen: eine Absage "BESETZT" vor dem
Schliessen kam in 5 von 5 Versuchen nicht an, wenn das "HALLO" des anderen
erst danach eintraf). `NET_CLOSE` haelt dabei nichts an. Dasselbe gilt am
Programmende.

## UTF-8 ueber TCP

`NET_RECV` dekodiert den empfangenen Byte-Strom als UTF-8. Da TCP ein reiner
Byte-Strom ohne Nachrichtengrenzen ist, kann ein Mehrbyte-Zeichen (Umlaut,
Emoji) theoretisch genau zwischen zwei RECV-Aufrufen zerschnitten ankommen.
`NET_RECV` haelt so einen unvollstaendigen Rest intern zurueck und liefert
ihn erst mit den naechsten Bytes vervollstaendigt aus — ein zerschnittenes
Zeichen wird also NIE als kaputtes Zeichen (`�`) sichtbar, unabhaengig von
`max_bytes` oder Netzwerk-Timing. (Bei UDP stellt sich das Problem praktisch
nicht: ein Datagramm kommt immer komplett-oder-gar-nicht an; nur ein zu
klein gewaehltes `max_bytes` kann ein Datagramm abschneiden.)

## Bytes statt Text

`NET_SEND` und `NET_RECV` sprechen UTF-8. Fuer alles andere -- ein Bild, eine
gepackte Datei, ein Geraet mit eigenem Format, eine HTTP-Antwort mit rohen
Bytes -- nimmt `NET_SEND` einen `BUFFER`, und `NET_RECV_BYTES` liefert einen.
Wer beides mischt, verliert nichts: was `NET_RECV` als angefangenes
Mehrbyte-Zeichen zurueckgehalten hat, gibt `NET_RECV_BYTES` zuerst heraus.

```basic
DIM b AS BUFFER : b = BUFFER_FROM_HEX("00fffe0a")
NET_SEND(sock, b)
DIM roh AS BUFFER : roh = NET_RECV_BYTES(sock, 4096)
PRINT BUFFER_TO_HEX$(roh)
```

Bei **UDP** genauso: `NET_UDP_SEND` nimmt einen `BUFFER`, und
`NET_UDP_RECV_BYTES` liefert ein Datagramm als `BUFFER`. Ein Spielstand mit
Kommazahlen ist kein UTF-8 -- ueber `NET_UDP_RECV` kaemen Bytes ueber 127
als Ersatzzeichen an.

```basic
IMPORT "net"
DIM sock AS NET_UDP : sock = NET_UDP_BIND(0, "127.0.0.1")
DIM paket AS BUFFER : paket = BUFFER_NEW(9)
BUFFER_SET(paket, 0, 2)                  ' Art des Pakets
BUFFER_SET_F32(paket, 1, 412.5)          ' x
BUFFER_SET_F32(paket, 5, 288.0)          ' y
NET_UDP_SEND(sock, "127.0.0.1", NET_UDP_PORT(sock), paket)
SLEEP(20)
DIM rein AS BUFFER : rein = NET_UDP_RECV_BYTES(sock, 512)
IF BUFFER_LEN(rein) > 0 THEN
    PRINT BUFFER_GET_F32(rein, 1); " von "; NET_UDP_LAST_HOST$(sock); ":"; NET_UDP_LAST_PORT(sock)
END IF
```

Eine Adresse wie `127.0.0.1` oder `::1` geht ohne Namensaufloesung hinaus;
nur ein Name (`"spielserver.local"`) wird je Paket aufgeloest (hoechstens
2 s). Wer oft an einen Namen sendet, loest ihn einmal auf -- etwa ueber das
erste Paket der Gegenseite und `NET_UDP_LAST_HOST$`.

## IPv6

`NET_TCP_LISTEN`/`NET_UDP_BIND` binden per Default auf allen IPv4-Interfaces
(wie bisher). Ein optionales zweites Argument `"::"` bindet stattdessen einen
reinen IPv6-Socket. Fuer Server, die sowohl IPv4- als auch IPv6-Clients
annehmen sollen, zwei Listener auf demselben Port oeffnen und beide pollen:

```basic
DIM lst4 AS NET_LISTENER
DIM lst6 AS NET_LISTENER
lst4 = NET_TCP_LISTEN(7000)
lst6 = NET_TCP_LISTEN(7000, "::")
```

Ausgehende Verbindungen (`NET_TCP_CONNECT`) sind bereits unabhaengig davon
IPv6-faehig — welche Adressfamilie verwendet wird, entscheidet die
DNS-Aufloesung von `host` automatisch.

## Externe Typen

| Typ | Wirkung |
|---|---|
| `NET_LISTENER` | TCP-Server-Socket (von `NET_TCP_LISTEN`) |
| `NET_SOCKET` | TCP-Verbindung (von `NET_TCP_ACCEPT` oder `NET_TCP_CONNECT`) |
| `NET_UDP` | UDP-Socket (gebunden oder offen) |

## Game-Patterns

**Mitspieler oder Geräte im eigenen Netz finden (UDP-Rundruf)** — wer sucht, ruft an `255.255.255.255`, das erreicht jeden Rechner im selben Netz (nicht das Internet):

```basic
IMPORT "net"
DIM ruf AS NET_UDP
ruf = NET_UDP_OPEN()
NET_UDP_SEND(ruf, "255.255.255.255", 4711, "wer spielt?")
```

Wer gefunden werden will, lauscht mit `NET_UDP_BIND(4711)` und antwortet an `NET_UDP_LAST_HOST$` und `NET_UDP_LAST_PORT`. Hat der Rechner mehrere Netze (Kabel und WLAN), geht der Ruf nur in eines; die Adresse eines Netzes, etwa `192.168.178.255`, trifft genau dieses. Bis 2026.62 lehnte das System den Ruf an `255.255.255.255` ab.

**Chat-Protokoll mit Length-Prefix** (gegen Fragmentierung):

```basic
' Senden: 4-stellige Laenge + Text
DIM len_str AS STRING
len_str = STR$(LEN(msg))
WHILE LEN(len_str) < 4
    len_str = "0" + len_str
WEND
NET_SEND(sock, len_str + msg)
```

**Position-Sync (UDP), 30 Hz** — sende alle ~33ms eine Position, statt jeden Frame. Spart Bandbreite und Server-Load.

## Caveat: Lokales Testen

`127.0.0.1` (Localhost) funktioniert immer. Wenn du Server auf einem Rechner und Client auf einem anderen testen willst:
- Server muss auf einer Interface-IP binden (Default `""` = alle Interfaces, OK).
- Firewall muss den Port durchlassen.
- Client braucht die LAN-IP des Servers.

**Server-Neustart auf demselben Port:** unter Windows (dem einzigen offiziell
unterstuetzten Zielsystem von dhrt) laesst sich ein Port direkt nach dem
Schliessen sofort wieder binden — anders als unter Linux/macOS gibt es hier
kein TIME_WAIT-bedingtes "Address already in use" ohne `SO_REUSEADDR`
(empirisch verifiziert). `NET_TCP_LISTEN` setzt daher bewusst kein
`SO_REUSEADDR`.

## Beispiel

[examples/72_net_chat.dh](../examples/72_net_chat.dh) zeigt einen kleinen Chat (TCP-Server + Client).

[examples/duell/main.dh](../examples/duell/main.dh) ist ein Echtzeit-Spiel fuer zwei: Verbinden und Rundenende ueber TCP, der Spielstand 30-mal je Sekunde als Binaerpaket ueber UDP, der Gast rechnet sein eigenes Schiff voraus und gleicht es mit jedem Stand des Wirts ab. [examples/duell/relay.dh](../examples/duell/relay.dh) spielt ein schlechtes Netz nach (Verzoegerung, Schwankung, Verlust) -- so laesst sich das alles auf EINEM Rechner ausprobieren: zwei Fenster, Wirt und Gast ueber `127.0.0.1`.

## In der nativen Runtime (dhrt)

`net` laeuft nativ mit dem Cargo-Feature `net` (reine `std::net`, keine zusaetzliche Crate). TCP-Listener/-Sockets + UDP, non-blocking per Default. Der Standard-Dev-Build (`python rust/build_runtime.py`) enthaelt `net` bereits.
