#!/bin/sh
# Fetches the scans of the Italian pack that are still missing, with curl alone (what
# tools/decks/fetch.py does, for whoever has no Python):
#
#     sh tools/decks/work/italian_1827/fetch.sh
#
# One file at a time, a quarter of a minute apart, saying who asks, as Wikimedia Commons
# wants of a script. A scan already there is not asked for again.
cd "$(dirname "$0")/scans" || exit 1
agent='escova15-deck-bot/1.0 (https://github.com/allansomensi/escova15) curl'
base='https://upload.wikimedia.org/wikipedia/commons/thumb'
name='Jeu_de_cartes_%C3%A0_enseignes_italiennes_-_estampe_-_btv1b10509186h_'
failed=0

# get <face> <the folder Commons keeps the file in> <its number in the pack>
get() {
    if [ -s "$1.jpg" ]; then
        return
    fi
    file="$name%28$3_of_81%29.jpg"
    if curl -sS -f --retry 3 --max-time 180 -A "$agent" -o "$1.jpg" "$base/$2/$file/960px-$file" && [ "$(wc -c < "$1.jpg")" -gt 20000 ]; then
        echo "$1"
    else
        rm -f "$1.jpg"
        echo "$1: not downloaded"
        failed=1
    fi
    sleep 15
}

get coins_04 a/ad 33
get coins_05 7/71 35
get coins_08 c/c0 25
get coins_09 1/12 23
get coins_10 9/93 21
get cups_01 9/94 67
get cups_02 5/51 69
get cups_05 5/58 75
get cups_06 2/22 77
get cups_07 5/5b 79
get cups_08 9/95 65
get cups_09 d/d4 63
get cups_10 a/af 61

if [ "$failed" = 1 ]; then
    echo "Some scans did not come: run this again in a few minutes."
    exit 1
fi
echo "All the scans are here: $(ls | wc -l) files."
