#!/usr/bin/env python3
"""Downloads the scans the Spanish deck is restored from.

The deck is a pack of the Spanish Catalan pattern printed by B. P. Grimaud in 1860, kept by
the Bibliothèque nationale de France (Gallica, ark:/12148/btv1b10513825g) and published on
Wikimedia Commons as public domain:

    https://commons.wikimedia.org/wiki/Category:Modern_Spanish_Catalan_deck_-_Grimaud_-_1860

    tools/spanish_deck/fetch.py <work dir>

writes <work dir>/scans/<suit>_<rank>.jpg, 960 pixels wide, named as the game's faces are.
Commons limits how fast it serves files, so the forty take some ten minutes; a file already
there is not asked for again.
"""
import json
import os
import subprocess
import sys
import time

AGENT = "card-art-research/0.1 (generic script client)"
API = "https://commons.wikimedia.org/w/api.php"
SUITS = [("coins", "Coins"), ("cups", "Cups"), ("swords", "Swords"), ("clubs", "Clubs")]
RANKS = ["Ace", "Two", "Three", "Four", "Five", "Six", "Seven", "Jack", "Knight", "King"]


def titles():
    """Face name -> the title of its file on Commons."""
    return {f"{suit}_{i + 1:02d}": f"File:Jeu d'Aluette - Grimaud - 1860 - {rank} of {name}.jpg" for suit, name in SUITS for i, rank in enumerate(RANKS)}


def curl(*args):
    return subprocess.run(["curl", "-s", "--max-time", "180", "-A", AGENT, *args], capture_output=True, text=True).stdout


def renditions(names):
    """File title -> the address of its 960 pixel rendition, in one request."""
    for wait in (0, 60, 90, 120, 180):
        time.sleep(wait)
        reply = curl("-G", API, "--data-urlencode", "action=query", "--data-urlencode", "titles=" + "|".join(names), "--data-urlencode", "prop=imageinfo", "--data-urlencode", "iiprop=url", "--data-urlencode", "iiurlwidth=960", "--data-urlencode", "format=json")
        try:
            pages = json.loads(reply)["query"]["pages"].values()
            return {p["title"]: p["imageinfo"][0]["thumburl"].split("?")[0] for p in pages}
        except (ValueError, KeyError):
            print("Commons is busy, waiting", flush=True)
    raise SystemExit("Commons did not answer")


def main(work):
    scans = os.path.join(work, "scans")
    os.makedirs(scans, exist_ok=True)
    wanted = titles()
    urls = renditions(list(wanted.values()))
    for face, title in wanted.items():
        dest = os.path.join(scans, face + ".jpg")
        if os.path.exists(dest) and os.path.getsize(dest) > 20000:
            continue
        for wait in (0, 30, 60, 120):
            time.sleep(wait)
            code = curl("-o", dest, "-w", "%{http_code}", urls[title])
            if code.strip() == "200" and os.path.getsize(dest) > 20000:
                break
        else:
            raise SystemExit(f"could not download {title}")
        print(face, flush=True)
        time.sleep(8)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
