#!/bin/sh
# Fetches the scans of six packs that may join the game's collection, all public domain,
# from Wikimedia Commons (scans of the Bibliothèque nationale de France), with curl alone:
#
#     sh tools/decks/work/candidates/fetch.sh
#
# Only the fronts: in these scans each front is followed by its back. One file at a time,
# a quarter of a minute apart, saying who asks, as Commons wants of a script: about 260
# files, a little over an hour. A scan already there is not asked for again, so the script
# can be stopped and run again.
cd "$(dirname "$0")" || exit 1
agent='escova15-deck-bot/1.0 (https://github.com/allansomensi/escova15) curl'
base='https://upload.wikimedia.org/wikipedia/commons/thumb'
failed=0

# get <the folder Commons keeps the file in> <its number in the pack>, with $dir and $name set
get() {
    mkdir -p "$dir"
    if [ -s "$dir/$2.jpg" ]; then
        return
    fi
    file="$name%28$2_of_$count%29.jpg"
    if curl -sS -f --retry 3 --max-time 180 -A "$agent" -o "$dir/$2.jpg" "$base/$1/$file/960px-$file" && [ "$(wc -c < "$dir/$2.jpg")" -gt 20000 ]; then
        echo "$dir $2"
    else
        rm -f "$dir/$2.jpg"
        echo "$dir $2: not downloaded"
        failed=1
    fi
    sleep 15
}


# Italian-suited pack by the Fabbrica Nazionale, Bologna, 19th century
dir=italian_bologna
count=80
name='Jeu_de_cartes_%C3%A0_enseignes_italiennes_-_estampe_-_btv1b10535064z_'
get d/d7 01
get a/ae 03
get 1/17 05
get 9/92 07
get a/ab 09
get 6/61 11
get a/a4 13
get a/a4 15
get 7/7a 17
get a/a7 19
get 5/56 21
get c/c8 23
get d/d3 25
get e/e2 27
get 4/45 29
get c/c3 31
get d/db 33
get 4/42 35
get e/e8 37
get 8/80 39
get 9/9e 41
get 6/66 43
get 4/4c 45
get 5/54 47
get 5/53 49
get f/fa 51
get 4/47 53
get 3/36 55
get 2/27 57
get b/bc 59
get b/bf 61
get 2/2b 63
get d/d0 65
get 7/7a 67
get d/d2 69
get b/bb 71
get d/d1 73
get 4/41 75
get 5/51 77
get 9/9b 79

# Spanish pack by José Cumplido, Madrid, 1860
dir=spanish_madrid_1860
count=80
name='Jeu_de_cartes_%C3%A0_enseignes_espagnoles_-_estampe_-_btv1b105158416_'
get c/c1 01
get 1/18 03
get 4/4c 05
get b/b9 07
get 3/39 09
get 1/12 11
get 1/1c 13
get 0/08 15
get 5/5c 17
get 5/57 19
get b/b1 21
get 4/4c 23
get c/cc 25
get 8/86 27
get 8/8d 29
get c/ce 31
get b/b6 33
get 8/8a 35
get 5/54 37
get 2/2c 39
get 0/02 41
get d/d8 43
get d/d4 45
get 6/65 47
get a/a4 49
get 7/7b 51
get 5/53 53
get f/f0 55
get c/c5 57
get 3/35 59
get e/eb 61
get d/db 63
get f/f8 65
get 9/9c 67
get a/aa 69
get 2/21 71
get 3/38 73
get 9/93 75
get 7/76 77
get 8/86 79

# Spanish pack by Braulio Fournier, Burgos, 1868-1888
dir=spanish_burgos
count=80
name='Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b105326557_'
get 5/57 01
get 0/0a 03
get c/c3 05
get c/c1 07
get 1/11 09
get e/e8 11
get 2/23 13
get 2/23 15
get a/af 17
get a/a7 19
get a/a5 21
get e/e2 23
get 4/4d 25
get 9/9d 27
get 6/6b 29
get 1/19 31
get 3/38 33
get a/ad 35
get 9/90 37
get c/c4 39
get 4/4e 41
get c/c7 43
get 4/40 45
get 0/00 47
get 3/3c 49
get 4/47 51
get 1/13 53
get e/e0 55
get 5/59 57
get 4/48 59
get c/c2 61
get a/a8 63
get 7/70 65
get 1/1f 67
get 0/04 69
get 8/80 71
get 8/82 73
get a/a2 75
get 2/29 77
get 0/0a 79

# Venetian pattern with two-headed courts
dir=venetian
count=104
name='Jeu_de_cartes_au_portrait_v%C3%A9nitien_%C3%A0_deux_t%C3%AAtes_-_jeu_de_cartes%2C_estampe_-_btv1b10520246r_'
get f/f8 001
get 3/34 003
get 0/0a 005
get a/aa 007
get 3/3c 009
get 5/5f 011
get d/da 013
get 4/4d 015
get b/bd 017
get c/c1 019
get 1/10 021
get 8/80 023
get 3/3a 025
get 7/77 027
get c/cf 029
get 8/84 031
get c/c6 033
get 5/55 035
get 8/85 037
get d/df 039
get 1/13 041
get e/e3 043
get 5/56 045
get e/eb 047
get 3/3c 049
get 4/40 051
get 5/50 053
get 8/89 055
get a/ad 057
get 3/31 059
get 9/99 061
get 9/9d 063
get 8/88 065
get 8/88 067
get 6/63 069
get e/e2 071
get 7/7e 073
get 9/90 075
get c/c6 077
get 5/54 079
get 6/65 081
get 4/4b 083
get 5/52 085
get 8/8f 087
get 5/5e 089
get e/ea 091
get d/d0 093
get 1/16 095
get 4/40 097
get b/b8 099
get d/d0 101
get 1/12 103

# Spanish pack by Rodolfo de Olea, Cádiz, 1901
dir=spanish_cadiz_1901
count=96
name='Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b10532663r_'
get b/b0 01
get b/be 03
get 4/45 05
get 6/66 07
get 9/98 09
get 1/1b 11
get a/a6 13
get 2/22 15
get 7/7c 17
get d/df 19
get 0/05 21
get 0/00 23
get b/b2 25
get e/ec 27
get 9/9c 29
get c/cd 31
get 8/88 33
get 7/73 35
get 5/51 37
get 2/2b 39
get 4/48 41
get c/c5 43
get 8/81 45
get a/a8 47
get f/f2 49
get 9/90 51
get e/e7 53
get 3/3a 55
get 1/1e 57
get f/f3 59
get c/c3 61
get 8/82 63
get f/f7 65
get 2/22 67
get 0/00 69
get a/a0 71
get 8/87 73
get a/ae 75
get 1/16 77
get e/ed 79
get 4/4d 81
get b/b4 83
get 1/11 85
get 6/62 87
get 8/88 89
get b/b3 91
get 8/80 93
get 4/49 95

# Spanish pack by Jaime García Fossas, Igualada, 1850-1900
dir=spanish_igualada
count=80
name='Jeu_de_cartes_au_portrait_espagnol_-_estampe_-_btv1b10532654s_'
get d/d8 01
get 6/6f 03
get 3/39 05
get 6/61 07
get 7/7a 09
get 9/98 11
get a/a6 13
get a/ae 15
get 4/45 17
get c/c9 19
get e/e6 21
get 9/96 23
get 1/19 25
get 6/69 27
get 1/11 29
get 7/76 31
get 1/15 33
get 4/41 35
get f/f1 37
get 6/68 39
get e/e3 41
get 7/7e 43
get 9/98 45
get 5/50 47
get 9/9c 49
get 9/9e 51
get 6/6f 53
get d/d0 55
get 5/58 57
get d/d4 59
get 5/58 61
get e/e1 63
get 6/6e 65
get f/f1 67
get 8/8d 69
get 0/0d 71
get 5/54 73
get 6/63 75
get 0/0c 77
get 3/3a 79

if [ "$failed" = 1 ]; then
    echo "Some scans did not come: run this again in a few minutes."
    exit 1
fi
echo "All the scans are here."
