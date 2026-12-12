#!/usr/bin/env python3
"""Makes the faces of the Spanish deck from the scans fetch.py downloads.

    tools/spanish_deck/fetch.py <work dir>
    tools/spanish_deck/build.py <work dir> [plain|indexed|bold]

Each scan is restored (restore.py) to the picture alone on white paper; the forty are then
set at one scale, the largest at which every one keeps clear of the frame and of the numbers
the game prints (game_print.py redoes its test), each centred on its 640x1000 face. Writes
<work dir>/faces/<suit>_<rank>.jpg, ready for assets/, and <work dir>/sheet.jpg: the forty as
the game prints them (with the numbers of `indexed` unless told otherwise).
Needs Pillow and numpy.
"""
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import game_print as game  # noqa: E402
import restore  # noqa: E402

SUITS = ["coins", "cups", "swords", "clubs"]
FELT = (22, 84, 62)
# What is painted out of a restored scan, as boxes (x0, y0, x1, y1) in its pixels.
PATCH = {
    # the maker's signature
    "cups_04": [(150, 936, 745, 1050), (322, 1050, 400, 1100)],
    # what was left of the corner number, where it touched the robe
    "clubs_10": [(792, 1335, 823, 1417), (770, 1370, 793, 1417)],
}


def faces_of():
    return [(f"{SUITS[s]}_{r + 1:02d}", s, r + 1) for s in range(4) for r in range(10)]


def pictures(work):
    """Every face's picture, restored: name -> (pixels, the height of its printed frame)."""
    out = {}
    for name, _, _ in faces_of():
        n, frame, lean = restore.restore(os.path.join(work, "scans", name + ".jpg"))
        art = (restore.art_only(n, frame) * 255 + 0.5).astype(np.uint8)
        for x0, y0, x1, y1 in PATCH.get(name, []):
            art[y0:y1, x0:x1] = 255
        out[name] = (art, frame[3] - frame[1])
        print(f"{name}: restored (leaned {lean:+.2f} degrees)", flush=True)
    return out


def fits(art, scale, value):
    face = restore.lay_out(art.astype(np.float32) / 255, scale)
    return all(game.clean(face, value, look) is None for look in game.LOOKS.values())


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


def sheet(work, look, width=3600):
    """The forty faces as the game prints them, on felt."""
    cw, ch, gap = game.W, game.H, 22
    img = Image.new("RGB", (10 * (cw + gap) + gap, 4 * (ch + gap) + gap), FELT)
    shadow = Image.new("L", img.size, 0)
    rad = round(cw * 0.05)
    cards = []
    for name, suit, value in faces_of():
        face = game.print_classic(Image.open(os.path.join(work, "faces", name + ".jpg")).convert("RGB"), suit, value, look)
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
    img.save(os.path.join(work, "sheet.jpg"), quality=92)


def main(work, look):
    arts = pictures(work)
    # the printed frame, as tall as the face
    scale = 1000.0 / float(np.median([h for _, h in arts.values()]))
    room = {name: largest(arts[name][0], scale, value) for name, _, value in faces_of()}
    tightest = min(room, key=room.get)
    q = math.floor(room[tightest] * 100) / 100
    print(f"set at {q:.2f} of the frame's height: {tightest} allows {room[tightest]:.3f}")
    os.makedirs(os.path.join(work, "faces"), exist_ok=True)
    for name, _, value in faces_of():
        face = restore.lay_out(arts[name][0].astype(np.float32) / 255, scale * q)
        for label, lk in game.LOOKS.items():
            bad = game.clean(face, value, lk)
            assert bad is None, f"{name}: the picture touches the {bad} in the {label} print"
        face.save(os.path.join(work, "faces", name + ".jpg"), quality=90)
    sheet(work, game.LOOKS[look])


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2] if len(sys.argv) == 3 else "indexed")
