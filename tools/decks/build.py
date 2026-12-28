#!/usr/bin/env python3
"""Makes the faces of a deck (catalogue.py) from the scans fetch.py downloads.

    tools/decks/fetch.py <deck> <work dir>
    tools/decks/build.py <deck> <work dir> [plain|indexed|bold]

Each scan is restored (restore.py) to the picture alone on white paper, and the pips of the
number cards are set on an exact grid (grid.py); the forty are then set at one scale, the
largest at which every one keeps clear of the frame and of the numbers the game prints
(game_print.py redoes its test), each centred on its 640x1000 face (a face the catalogue
lists under `own` is set smaller if it must be, alone), and the pips of coins, cups and
swords trued on it (settle.py). Writes
<work dir>/faces/<suit>_<rank>.jpg, ready for assets/decks/<deck>/, and <work dir>/sheet.jpg:
the forty as the game prints them (with the numbers of `indexed` unless told otherwise). A
deck is fitted to both ways the game numbers its courts, 8, 9, 10 and 10, 11, 12, and gets
a second sheet, sheet_10_11_12.jpg, with the latter.
The restored scans are kept in <work dir>/restored: delete it to restore them again.
Needs Pillow and numpy.
"""
import glob
import json
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import game_print as game  # noqa: E402
import grid  # noqa: E402
import restore  # noqa: E402
import settle  # noqa: E402
import stamp  # noqa: E402
from catalogue import DECKS, faces as faces_of  # noqa: E402

FELT = (22, 84, 62)


def restored(deck, work, name):
    """A face's picture alone on white, and its printed frame; kept from one run to the next."""
    kept = os.path.join(work, "restored", name)
    # what the restoration was made with: another recipe, and it is made again
    numbered = name not in deck.get("unnumbered", [])
    how = json.loads(json.dumps([deck.get("tone"), deck.get("frame"), deck.get("specks", 0), deck.get("bits", 0), deck.get("dry", {}).get(name, []), numbered, deck.get("deepen"), name in deck.get("fine", [])]))
    if os.path.exists(kept + ".npy") and (not os.path.exists(kept + ".how") or json.load(open(kept + ".how")) == how):
        return np.load(kept + ".npy"), json.load(open(kept + ".json"))
    scan = glob.glob(os.path.join(work, "scans", name + ".*"))[0]
    n, frame, lean = restore.restore(scan, deck.get("tone"), deck.get("frame"), deck.get("dry", {}).get(name, []))
    art = restore.art_only(n, frame, specks=deck.get("specks", 0), numbered=numbered, bits=deck.get("bits", 0))
    if deck.get("deepen"):
        art = restore.deepen(art, **dict(deck["deepen"], lone=0 if name in deck.get("fine", []) else deck["deepen"].get("lone", 0)))
    art = (art * 255 + 0.5).astype(np.uint8)
    os.makedirs(os.path.dirname(kept), exist_ok=True)
    np.save(kept + ".npy", art)
    json.dump([float(v) for v in frame], open(kept + ".json", "w"))
    json.dump(how, open(kept + ".how", "w"))
    print(f"{name}: restored (leaned {lean:+.2f} degrees)", flush=True)
    return art, frame


def pictures(deck, work):
    """Every face's picture, ready to lay out: name -> (pixels, the height of its printed
    frame)."""
    out = {}
    for name, _, value in faces_of():
        art, frame = restored(deck, work, name)
        art = art.copy()
        if name in deck.get("stamp", {}).get("at", {}):
            art = stamp.lift(art, stamp.shape_of(deck["stamp"]["shape"]), deck["stamp"]["ink"], *deck["stamp"]["at"][name])
        for x0, y0, x1, y1 in deck.get("patch", {}).get(name, []):
            art[y0:y1, x0:x1] = 255
        for x0, y0, x1, y1, what in deck.get("mend", {}).get(name, []):
            art = restore.mend(art, x0, y0, x1, y1, what)
        for x0, y0, x1, y1, other, *where in deck.get("graft", {}).get(name, []):
            art = restore.graft(art, x0, y0, x1, y1, restored(deck, work, other)[0], *where)
        if 2 <= value <= 7:
            art, moved = grid.align(art, value, frame[2] - frame[0], frame[3] - frame[1])
            far = max((max(abs(dx), abs(dy)) for *_, dx, dy in moved), default=None)
            print(f"{name}: " + ("pips left as they are" if far is None else f"{len(moved)} pieces set on the grid, {far} pixels at most"), flush=True)
        out[name] = (art, frame[3] - frame[1])
    return out


def numbers(value):
    """What may be printed on a card worth `value`: its value or, as the player has it, the
    10, 11 and 12 of the page, the knight and the king."""
    return [value, value + 2] if value >= 8 else [value]


def fits(art, scale, value):
    face = restore.lay_out(art.astype(np.float32) / 255, scale)
    return all(game.clean(face, n, look) is None for look in game.LOOKS.values() for n in numbers(value))


def largest(art, scale, value):
    """How much larger or smaller than `scale` the picture can be set and still print clean."""
    lo, hi = 0.6, 1.12
    if fits(art, scale * hi, value):
        return hi
    for _ in range(9):
        mid = (lo + hi) / 2
        if fits(art, scale * mid, value):
            lo = mid
        else:
            hi = mid
    return lo


def sheet(work, look, spanish=False, width=3600):
    """The forty faces as the game prints them, on felt; `spanish` for the page, the knight
    and the king numbered 10, 11 and 12."""
    cw, ch, gap = game.W, game.H, 22
    img = Image.new("RGB", (10 * (cw + gap) + gap, 4 * (ch + gap) + gap), FELT)
    shadow = Image.new("L", img.size, 0)
    rad = round(cw * 0.05)
    cards = []
    for name, suit, value in faces_of():
        number = value + 2 if spanish and value >= 8 else value
        face = game.print_classic(Image.open(os.path.join(work, "faces", name + ".jpg")).convert("RGB"), suit, number, look, as_laid=suit < 3 and 2 <= value <= 7)
        x, y = gap + (value - 1) * (cw + gap), gap + suit * (ch + gap)
        ImageDraw.Draw(shadow).rounded_rectangle([x + 2, y + 5, x + cw + 2, y + ch + 5], rad, fill=150)
        cards.append((face, x, y))
    img.paste(Image.new("RGB", img.size, (6, 30, 22)), (0, 0), shadow.filter(ImageFilter.GaussianBlur(7)))
    ss = 3
    corner = Image.new("L", (cw * ss, ch * ss), 0)
    ImageDraw.Draw(corner).rounded_rectangle([0, 0, cw * ss - 1, ch * ss - 1], rad * ss, fill=255)
    corner = corner.resize((cw, ch), Image.LANCZOS)
    for face, x, y in cards:
        img.paste(face, (x, y), corner)
    img = img.resize((width, round(img.height * width / img.width)), Image.LANCZOS)
    img.save(os.path.join(work, "sheet_10_11_12.jpg" if spanish else "sheet.jpg"), quality=92)


def main(deck, work, look):
    deck = DECKS[deck]
    arts = pictures(deck, work)
    # the printed frame, as tall as the face
    scale = 1000.0 / float(np.median([h for _, h in arts.values()]))
    room = {name: largest(arts[name][0], scale, value) for name, _, value in faces_of()}
    # a picture that fills its frame is set as large as it goes, and the others do not wait for it
    own = set(deck.get("own", []))
    tightest = min((name for name in room if name not in own), key=room.get)
    q = math.floor(room[tightest] * 100) / 100
    print(f"set at {q:.2f} of the frame's height: {tightest} allows {room[tightest]:.3f}")
    os.makedirs(os.path.join(work, "faces"), exist_ok=True)
    for name, _, value in faces_of():
        at = min(q, math.floor(room[name] * 100) / 100) if name in own else q
        if at != q:
            print(f"{name}: set at {at:.2f}")
        face = restore.lay_out(arts[name][0].astype(np.float32) / 255, scale * at)
        suit = name.split("_")[0]
        laid = suit in settle.SUITS and 2 <= value <= 7
        trued = settle.settle(np.asarray(face), suit, value) if laid else None
        if trued:
            print(f"{name}: {trued[1]}")
            face = Image.fromarray(trued[0])
        kept = os.path.join(work, "faces", name + ".jpg")
        face.save(kept, quality=86, optimize=True)
        # the file is what the game prints
        face = Image.open(kept).convert("RGB")
        for label, lk in game.LOOKS.items():
            for n in numbers(value):
                bad = game.clean(face, n, lk, as_laid=laid)
                assert bad is None, f"{name}: the picture touches the {bad} in the {label} print"
    sheet(work, game.LOOKS[look])
    sheet(work, game.LOOKS[look], spanish=True)


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4) or sys.argv[1] not in DECKS:
        raise SystemExit(__doc__ + "\ndecks: " + ", ".join(DECKS))
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) == 4 else "indexed")
