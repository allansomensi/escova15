#!/usr/bin/env python3
"""Looks for flashes in a run of the game: a frame unlike both its neighbours.

Record every frame of a run (the game steps a fixed 0.05 s per frame while recording):

    ESCOVA_SHOT=/tmp/run/f.png ESCOVA_SHOT_EVERY=1 ESCOVA_SHOT_FRAMES=300 \\
    ESCOVA_WINDOW=800x450 ESCOVA_GO=home ESCOVA_KEYS="40:Tab,50:Enter,90:Escape" \\
    ESCOVA_DATA_DIR=/tmp/run/data cargo run --release -p escova15

then run `tools/flicker.py /tmp/run`. Each line printed is a frame to look at: the whole
screen, or blocks of it, changed and changed back within one frame. Cards flying fast
across the table show up as one or two blocks and are fine; anything else is a flash.
Needs Pillow and numpy.
"""
import glob
import sys

import numpy as np
from PIL import Image


def load(path):
    return np.asarray(Image.open(path).convert("L").resize((200, 112)), dtype=np.float32)


def blocks(img):
    return img.reshape(8, 14, 8, 25).mean(axis=(1, 3))


def main(folder):
    files = sorted(glob.glob(folder + "/*_[0-9][0-9][0-9][0-9][0-9].png"))
    hits = 0
    window = []
    for i, f in enumerate(files):
        window.append(load(f))
        if len(window) < 3:
            continue
        a, b, c = window
        dab, dbc, dac = np.abs(a - b).mean(), np.abs(b - c).mean(), np.abs(a - c).mean()
        name = files[i - 1]
        if dab > 4 and dbc > 4 and dac < min(dab, dbc) * 0.5:
            print(f"{name}: the whole frame differs from both neighbours ({dab:.1f}, {dbc:.1f})")
            hits += 1
        else:
            ba, bb, bc = blocks(a), blocks(b), blocks(c)
            n = int(((np.abs(ba - bb) > 25) & (np.abs(bb - bc) > 25) & (np.abs(ba - bc) < 8)).sum())
            if n:
                print(f"{name}: {n} block(s) changed and changed back")
                hits += 1
        window.pop(0)
    print(f"{len(files)} frames, {hits} to look at")
    return 1 if hits else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
