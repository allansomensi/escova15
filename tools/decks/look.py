#!/usr/bin/env python3
"""Shows a restored scan under a ruled grid, to find the boxes of a deck's `patch` and `mend`.

    tools/decks/look.py <work dir> <face> <out.png> [x0 y0 x1 y1]

Writes the restored picture of <face> (or the part of it given, in its own pixels), enlarged
to some 1400 pixels, with a line every 50 pixels and its place written on it.
Needs Pillow and numpy; build.py must have restored the deck first.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw


def main(work, face, out, part):
    art = np.load(os.path.join(work, "restored", face + ".npy"))
    h, w = art.shape[:2]
    x0, y0, x1, y1 = part or (0, 0, w, h)
    img = Image.fromarray(art[y0:y1, x0:x1])
    k = max(1, round(1400 / max(img.size)))
    img = img.resize((img.width * k, img.height * k), Image.NEAREST if k > 2 else Image.LANCZOS)
    draw = ImageDraw.Draw(img)
    step = 50 if max(x1 - x0, y1 - y0) > 400 else 10
    for x in range(-(-x0 // step) * step, x1, step):
        draw.line([((x - x0) * k, 0), ((x - x0) * k, img.height)], fill=(0, 160, 255) if x % (5 * step) else (255, 0, 160))
        draw.text(((x - x0) * k + 2, 2), str(x), fill=(0, 0, 0))
    for y in range(-(-y0 // step) * step, y1, step):
        draw.line([(0, (y - y0) * k), (img.width, (y - y0) * k)], fill=(0, 160, 255) if y % (5 * step) else (255, 0, 160))
        draw.text((2, (y - y0) * k + 2), str(y), fill=(0, 0, 0))
    img.save(out)


if __name__ == "__main__":
    if len(sys.argv) not in (4, 8):
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2], sys.argv[3], [int(v) for v in sys.argv[4:]] or None)
