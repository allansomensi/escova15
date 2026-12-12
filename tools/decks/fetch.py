#!/usr/bin/env python3
"""Downloads the scans a deck is restored from: public-domain packs on Wikimedia Commons,
listed in catalogue.py.

    tools/decks/fetch.py <deck> <work dir>

writes <work dir>/scans/<suit>_<rank>.jpg (or .png, as the deck's files are), 960 pixels
wide, named as the game's faces are. Commons limits how fast it serves files, so the forty
take a quarter of an hour, and longer when it asks to wait; a file already there is not
asked for again, and one Commons turns down twice is left for the next run.

Commons only serves scripts that say who runs them (its robot policy, https://w.wiki/4wJS):
put a name for the script, with "bot" in it, and a way to reach you in DECKS_AGENT, for
instance

    DECKS_AGENT="deck-restoring-bot/1.0 (https://example.org/me; me@example.org) curl/8"

It asks for one file at a time, at one of the sizes Commons keeps, and waits as long as
Commons says when it answers 429.
"""
import hashlib
import os
import subprocess
import sys
import time
import urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from catalogue import DECKS  # noqa: E402

AGENT = os.environ.get("DECKS_AGENT", "").strip()
FILES = "https://upload.wikimedia.org/wikipedia/commons/thumb"


def rendition(title):
    """The address of the 960 pixel rendition of a file, which Commons keeps in a folder
    named after the MD5 of the file's name."""
    name = title.removeprefix("File:").replace(" ", "_")
    md5 = hashlib.md5(name.encode()).hexdigest()
    name = urllib.parse.quote(name)
    return f"{FILES}/{md5[0]}/{md5[:2]}/{name}/960px-{name}"


def download(url, dest):
    """Fetches `url` into `dest`; returns the reply's status, how long Commons asks to wait
    before the next request, if it says, and whether it turned the request down under its
    robot policy."""
    head = dest + ".head"
    code = subprocess.run(["curl", "-s", "--max-time", "180", "-A", AGENT, "-D", head, "-o", dest, "-w", "%{http_code}", url], capture_output=True, text=True).stdout.strip()
    wait = 0
    if os.path.exists(head):
        for line in open(head, errors="replace"):
            if line.lower().startswith("retry-after:") and line.split(":", 1)[1].strip().isdigit():
                wait = int(line.split(":", 1)[1])
        os.remove(head)
    refused = code != "200" and os.path.exists(dest) and b"robot policy" in open(dest, "rb").read(20000)
    return code, wait, refused


def main(deck, work):
    if not AGENT:
        raise SystemExit("Commons asks who is downloading: set DECKS_AGENT (see the top of this file)")
    scans = os.path.join(work, "scans")
    os.makedirs(scans, exist_ok=True)
    missing = []
    for face, title in DECKS[deck]["titles"].items():
        dest = os.path.join(scans, face + os.path.splitext(title)[1].lower())
        if os.path.exists(dest) and os.path.getsize(dest) > 20000:
            continue
        for attempt in range(6):
            code, wait, refused = download(rendition(title), dest)
            if code == "200" and os.path.getsize(dest) > 20000:
                print(face, flush=True)
                break
            if os.path.exists(dest):
                os.remove(dest)
            if code == "404":
                raise SystemExit(f"no such file: {title}")
            if refused and attempt == 1:
                # asking again changes nothing: the file is left for another day, or another network
                print(f"{face}: Commons turns the request down (its robot policy)", flush=True)
                missing.append(face)
                break
            # Commons is busy: as long as it asks, or longer each time
            wait = max(wait + 15, 60 * (attempt + 1))
            print(f"Commons {'turns the request down' if refused else 'is busy'} ({code}), waiting {wait} s", flush=True)
            time.sleep(wait)
        else:
            raise SystemExit(f"could not download {title}")
        time.sleep(15)
    if missing:
        raise SystemExit(f"{len(missing)} files still to download: " + " ".join(missing))


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in DECKS:
        raise SystemExit(__doc__ + "\ndecks: " + ", ".join(DECKS))
    main(sys.argv[1], sys.argv[2])
