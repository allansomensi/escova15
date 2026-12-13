#!/bin/sh
# Fetches the thirteen scans fetch.sh did not get, of the four packs that were chosen:
#
#     sh tools/decks/work/candidates/fetch_missing.sh
#
# One file at a time, twenty seconds apart, saying who asks, as Commons wants of a script.
# A scan Commons will not give at the width the others have is asked for a size larger, and
# then whole: it is brought to their width when it is restored. A scan already there is not
# asked for again, so the script can be stopped and run again.
cd "$(dirname "$0")" || exit 1
agent='escova15-deck-bot/1.0 (https://github.com/allansomensi/escova15) curl'
base='https://upload.wikimedia.org/wikipedia/commons'
failed=0

# get <the folder Commons keeps the file in> <its number in the pack>, with $dir, $name and $count set
get() {
    if [ -s "$dir/$2.jpg" ]; then
        return
    fi
    file="$name%28$2_of_$count%29.jpg"
    for url in "$base/thumb/$1/$file/960px-$file" "$base/thumb/$1/$file/1280px-$file" "$base/$1/$file"; do
        if curl -sS -f --retry 2 --max-time 300 -A "$agent" -o "$dir/$2.jpg" "$url" && [ "$(wc -c < "$dir/$2.jpg")" -gt 20000 ]; then
            echo "$dir $2"
            sleep 20
            return
        fi
        rm -f "$dir/$2.jpg"
        sleep 20
    done
    echo "$dir $2: not downloaded"
    failed=1
}

dir=italian_bologna
count=80
name='Jeu_de_cartes_%C3%A0_enseignes_italiennes_-_estampe_-_btv1b10535064z_'
get a/ab 09
get 5/53 49
get 4/47 53

dir=spanish_burgos
count=80
name='Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b105326557_'
get c/c1 07

dir=spanish_cadiz_1901
count=96
name='Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b10532663r_'
get e/e7 53
get c/c3 61
get 8/87 73

dir=spanish_igualada
count=80
name='Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b10532654s_'
get 4/41 35
get f/f1 37
get 6/68 39
get 5/50 47
get 8/8d 69
get 0/0d 71

exit $failed
