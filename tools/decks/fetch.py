#!/usr/bin/env python3
"""Downloads the scans a deck is restored from: public-domain packs on Wikimedia Commons,
listed in catalogue.py.

    tools/decks/fetch.py <deck> <work dir>

writes <work dir>/scans/<suit>_<rank>.jpg (or .png, as the deck's files are), 960 pixels
wide, named as the game's faces are. Commons limits how fast it serves files, so the forty
take some ten minutes; a file already there is not asked for again.
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from catalogue import DECKS  # noqa: E402

AGENT = "card-art-research/0.1 (generic script client)"
API = "https://commons.wikimedia.org/w/api.php"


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


def main(deck, work):
    scans = os.path.join(work, "scans")
    os.makedirs(scans, exist_ok=True)
    wanted = DECKS[deck]["titles"]
    urls = renditions(list(wanted.values()))
    for face, title in wanted.items():
        dest = os.path.join(scans, face + os.path.splitext(title)[1].lower())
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
    if len(sys.argv) != 3 or sys.argv[1] not in DECKS:
        raise SystemExit(__doc__ + "\ndecks: " + ", ".join(DECKS))
    main(sys.argv[1], sys.argv[2])
