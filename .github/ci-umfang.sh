#!/usr/bin/env bash
# Der schmale Weg der CI (ci.yml, Job `umfang`): fasst ein Pull Request nur
# Pakete, eigene Module oder das Handbuch an, braucht er nicht die volle
# Runtime-CI (rund eine Stunde auf drei Systemen). Dann baut allein der
# Linux-Laeufer dhrt und prueft die Sammlungen, die solche Aenderungen
# betreffen; die uebrigen Pflichtpruefungen enden gleich gruen. Der Lauf auf
# `main` nach dem Merge ist immer der volle.
#
#   ci-umfang.sh [datei]
#
# Liest Zeilen "ART<Tab>PFAD" (A neu, M geaendert, D geloescht; eine
# Umbenennung ist D + A) aus der Datei oder von stdin und schreibt zwei
# Zeilen fuer $GITHUB_OUTPUT:
#
#   schmal=true|false
#   sammlungen=<Pruefsammlungen, mit Leerzeichen getrennt>
#
# Schmal ist ein PR nur, wenn JEDE Datei hierher gehoert:
#   bibliotheken/**, rust/module/**, docs/**, README.md, README.de.md,
#   .github/workflows/modul.yml (prueft modul-probe.yml),
#   die Sammlungen der Pakete und Module (werkzeugkette/bibliothek_*.dhtest,
#   modul_*.dhtest, bibliotheken.dhtest, paket.dhtest) und NEUE Dateien in
#   tests/pruef/_hilfen/ (eine neue Hilfe aendert keine bestehende Probe).
# Alles andere -- Runtime, Daten, IDE, Werkzeuge, andere Proben, geaenderte
# Hilfen, diese Datei und ci.yml selbst -- nimmt den vollen Weg.
# Geprueft in tests/pruef/werkzeugkette/ci_umfang.dhtest.
set -u
cd "$(dirname "$0")/.." || exit 1

W=tests/pruef/werkzeugkette
schmal=true
gesehen=0
sammlungen="$W/bibliotheken.dhtest $W/paket.dhtest $W/doku_pruefungen.dhtest tests/pruef/werkzeuge/werkzeug_website.dhtest"

dazu() {
    case " $sammlungen " in
        *" $1 "*) ;;
        *) sammlungen="$sammlungen $1" ;;
    esac
}

while IFS=$'\t' read -r art pfad || [ -n "${art:-}" ]; do
    art=${art%$'\r'}
    pfad=${pfad%$'\r'}
    [ -z "${pfad:-}" ] && continue
    gesehen=1
    case "$pfad" in
        bibliotheken/*/*)
            n=${pfad#bibliotheken/}
            n=${n%%/*}
            [ -f "$W/bibliothek_$n.dhtest" ] && dazu "$W/bibliothek_$n.dhtest"
            ;;
        rust/module/*/*)
            n=${pfad#rust/module/}
            n=${n%%/*}
            [ -f "$W/modul_$n.dhtest" ] && dazu "$W/modul_$n.dhtest"
            ;;
        bibliotheken/* | rust/module/* | docs/* | README.md | README.de.md | .github/workflows/modul.yml)
            ;;
        "$W"/bibliothek_*.dhtest | "$W"/modul_*.dhtest)
            [ "$art" != D ] && dazu "$pfad"
            ;;
        "$W/bibliotheken.dhtest" | "$W/paket.dhtest")
            ;;
        tests/pruef/_hilfen/*)
            [ "$art" = A ] || schmal=false
            ;;
        *)
            schmal=false
            ;;
    esac
done < "${1:-/dev/stdin}"

# Ohne eine einzige Datei (Liste nicht lesbar) lieber voll.
[ "$gesehen" = 1 ] || schmal=false
echo "schmal=$schmal"
echo "sammlungen=$sammlungen"
