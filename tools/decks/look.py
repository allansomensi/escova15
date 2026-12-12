#!/usr/bin/env python3
"""Shows a restored scan under a ruled grid, to find the boxes of a deck's `patch` and `mend`
and to see what they do.

    tools/decks/look.py <deck> <work dir> <face> <out.png> [x0 y0 x1 y1]

Writes the restored picture of <face> (or the part of it given, in its own pixels) as it is
and, beside it, patched, mended and grafted as the catalogue says, both enlarged, with a line every
50 pixels (every 10 on a small part) and its place written on it.
Needs Pillow and numpy; build.py must have restored the deck first.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import restore  # noqa: E402
from catalogue import DECKS  # noqa: E402


def ruled(art, x0, y0, x1, y1):
    img = Image.fromarray(art[y0:y1, x0:x1])
    k = max(1, round(1000 / max(img.size)))
    img = img.resize((img.width * k, img.height * k), Image.NEAREST if k > 2 else Image.LANCZOS)
    draw = ImageDraw.Draw(img)
    step = 50 if max(x1 - x0, y1 - y0) > 400 else 10
    for x in range(-(-x0 // step) * step, x1, step):
        draw.line([((x - x0) * k, 0), ((x - x0) * k, img.height)], fill=(0, 160, 255) if x % (5 * step) else (255, 0, 160))
        draw.text(((x - x0) * k + 2, 2), str(x), fill=(0, 0, 0))
    for y in range(-(-y0 // step) * step, y1, step):
        draw.line([(0, (y - y0) * k), (img.width, (y - y0) * k)], fill=(0, 160, 255) if y % (5 * step) else (255, 0, 160))
        draw.text((2, (y - y0) * k + 2), str(y), fill=(0, 0, 0))
    return img


def main(deck, work, face, out, part):
    art = np.load(os.path.join(work, "restored", face + ".npy"))
    h, w = art.shape[:2]
    part = part or (0, 0, w, h)
    done = art.copy()
    for x0, y0, x1, y1 in deck.get("patch", {}).get(face, []):
        done[y0:y1, x0:x1] = 255
    for x0, y0, x1, y1, what in deck.get("mend", {}).get(face, []):
        done = restore.mend(done, x0, y0, x1, y1, what)
    for x0, y0, x1, y1, other, *where in deck.get("graft", {}).get(face, []):
        done = restore.graft(done, x0, y0, x1, y1, np.load(os.path.join(work, "restored", other + ".npy")), *where)
    a, b = ruled(art, *part), ruled(done, *part)
    both = Image.new("RGB", (a.width + b.width + 8, a.height), (0, 0, 0))
    both.paste(a, (0, 0))
    both.paste(b, (a.width + 8, 0))
    both.save(out)


if __name__ == "__main__":
    if len(sys.argv) not in (5, 9) or sys.argv[1] not in DECKS:
        raise SystemExit(__doc__)
    main(DECKS[sys.argv[1]], sys.argv[2], sys.argv[3], sys.argv[4], [int(v) for v in sys.argv[5:]] or None)
