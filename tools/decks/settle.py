#!/usr/bin/env python3
"""Trues the pips of finished faces, without their scans.

    tools/decks/settle.py <folder of faces> [--check]

for instance `tools/decks/settle.py assets/decks/spanish_burgos`. build.py sets the pips by
the box around each one, and a box is not where the eye sees a sword: a guard that bows to
one side pulls the box with it, and leaves the blades unevenly spaced. Here, on the 2 to the
7 of coins, cups and swords:

* a sword is placed by the line of its blade, and turned upright (or level) if it leans;
* a coin or a cup is placed by its body, whatever dirt or stray ink stands beside it;
* every column then has one x and every row one y, the columns mirrored about the middle of
  the 640x1000 face, a lone one on it.

The game prints these faces as they lie on their canvas, and centres the others by their
picture (`print_classic` in crates/game/src/assets.rs). Swords that touch one another or are
tied by a ribbon are only moved together. Clubs, which have no straight line, are left alone.
A face already true is not written again: running the script twice changes next to nothing. `--check` only says
what it would do. Needs Pillow and numpy.
"""
import math
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import game_print as game  # noqa: E402
import grid  # noqa: E402

W, H = 640, 1000
CELL = 2
INK = 215
# how far apart, in pixels, pips of one column or one row may stand
NEAR = 20
# a sword leaning less than this, in degrees, is upright
LEAN = 0.4
# and a face with none leaning more than this is left as it is
LEANING = 0.6
# a face whose pips are all within this of their place, in pixels, is left as it is
TRUE = 2.5
# and farther than this from it, in pixels, a pip has been taken for what it is not
FAR = 40
SUITS = ["coins", "cups", "swords"]


def body(mask):
    """The middle of a pip: of the columns it fills, not those of the strokes that stray, and
    of its rows, from the knob of a lid to the foot."""
    cols, rows = mask.sum(0), mask.sum(1)
    xs, ys = np.nonzero(cols >= 0.12 * cols.max())[0], np.nonzero(rows >= 6)[0]
    return (xs[0] + xs[-1] + 1) / 2, (ys[0] + ys[-1] + 1) / 2


def blade(mask):
    """The line of the blade of an upright sword: (x at the middle of its height, lean in
    degrees). The blade is the longer side of the guard, which is the widest part."""
    rows = np.nonzero(mask.any(1))[0]
    y0, y1 = int(rows[0]), int(rows[-1]) + 1
    left = np.where(mask.any(1), mask.argmax(1), 0)
    right = np.where(mask.any(1), mask.shape[1] - mask[:, ::-1].argmax(1), 0)
    wide = (right - left).astype(float)
    guard = y0 + int(np.argmax(np.convolve(wide[y0:y1], np.ones(5), "same")))
    if y1 - guard > guard - y0:
        n = y1 - guard
        ys = np.arange(guard + n // 4, y1 - n // 10)
    else:
        n = guard - y0
        ys = np.arange(y0 + n // 10, guard - n // 4)
    mid = (left[ys] + right[ys]) / 2
    ok = (wide[ys] > 0) & (wide[ys] <= 1.25 * np.median(wide[ys]))
    for _ in range(4):
        k, m = np.polyfit(ys[ok], mid[ok], 1)
        off = np.abs(mid - (k * ys + m))
        ok &= off < max(1.0, 2.5 * float(np.median(off[ok])))
    return k * (y0 + y1) / 2 + m, math.degrees(math.atan(k))


def pieces(art, suit, value):
    """The pips of a face, and what else lies on it: a list of (mask, is a pip). No pips when
    they do not stand apart."""
    ink = art.min(2) < INK
    low = ink.reshape(H // CELL, CELL, W // CELL, CELL).any((1, 3))
    lab, n = grid.label(low)
    size = np.bincount(lab.ravel(), minlength=n + 1)
    size[0] = 0
    big = [int(i) for i in np.argsort(size)[::-1] if size[i] >= 0.12 * size.max()]
    # the pips are the pieces of one size; one of them may be larger, in the middle of a five
    best = []
    for k in range(len(big)):
        run = [i for i in big[k:] if size[i] >= 0.7 * size[big[k]]]
        if len(run) in (value, value - 1) and len(run) > len(best):
            best = run
    if len(best) == value - 1:
        middle = [i for i in big if size[i] > size[best[0]]]
        if suit == "swords" or value != 5 or len(middle) != 1:
            return []
        best = best + middle
    if len(best) != value:
        return []
    # what lies beside a piece goes with it
    owner = np.where(np.isin(lab, big), lab, 0)
    for _ in range(16):
        owner = grid.spread(owner)
    whole = np.zeros(n + 1, np.int32)
    for i in range(1, n + 1):
        if i in big:
            whole[i] = i
        else:
            near = owner[lab == i]
            near = near[near > 0]
            whole[i] = int(np.bincount(near).argmax()) if len(near) else 0
    cells = grid.spread(whole[lab])

    def full(m):
        return np.repeat(np.repeat(m, CELL, 0), CELL, 1)

    out = [dict(all=full(cells == i), ink=full(lab == i) & ink, pip=i in best) for i in big]
    taken = np.zeros((H, W), bool)
    for p in out:
        taken |= p["all"]
    out.append(dict(all=~taken, ink=~taken & ink, pip=False))
    return out


def spans(mask):
    """The width and the height of a piece."""
    ys, xs = np.nonzero(mask)
    return np.ptp(xs) + 1, np.ptp(ys) + 1


def posed(pips, value):
    """Whether these are the swords of the card: all upright, but for the one lying across a
    five or a seven, and for the four."""
    if value == 4:
        return True
    boxes = [spans(p["ink"]) for p in pips]
    across = sum(w > 2 * h for w, h in boxes)
    return across == value % 2 * (value > 3) and sum(h > 2 * w for w, h in boxes) == value - across


def place(p, suit, value):
    """Where a pip is, (x, y), and how much it leans; the swords of a four stand aslant."""
    x, y = body(p["ink"])
    lean = 0.0
    if suit == "swords" and value != 4:
        ys, xs = np.nonzero(p["ink"])
        w, h = spans(p["ink"])
        y, x = (ys.min() + ys.max() + 1) / 2, (xs.min() + xs.max() + 1) / 2
        if h > 2 * w:
            x, lean = blade(p["ink"])
        elif w > 2 * h:
            y, lean = blade(p["ink"].T)
            lean = -lean
    return x, y, lean


def lines(values, middle, mirror):
    """The place of each value on lines: those near one another share one; with `mirror` the
    lines are set in pairs about `middle`, else they are moved together to it."""
    groups = grid.clusters(values, NEAR)
    at = [float(np.mean([values[i] for i in g])) for g in groups]
    n = len(at)
    shift = middle - (at[0] + at[-1]) / 2
    to = [a + shift for a in at]
    if mirror:
        for a in range(n):
            half = (at[n - 1 - a] - at[a]) / 2
            to[a] = middle - half
    out = [0.0] * len(values)
    for g, group in enumerate(groups):
        for i in group:
            out[i] = to[g]
    return out, shift


def moved(art, mask, x, y, dx, dy, lean):
    """The piece under `mask` alone on white, moved, and turned by `lean` about (x, y)."""
    alone = np.where(mask[..., None], art, 255).astype(np.uint8)
    img = Image.fromarray(alone)
    if lean == 0:
        out = Image.new("RGB", (W, H), (255, 255, 255))
        out.paste(img, (round(dx), round(dy)))
        return np.asarray(out)
    # from the new place of a pixel to where it was
    c, s = math.cos(math.radians(lean)), math.sin(math.radians(lean))
    tx, ty = x + dx, y + dy
    back = (c, s, x - c * tx - s * ty, -s, c, y + s * tx - c * ty)
    return np.asarray(img.transform((W, H), Image.AFFINE, back, Image.BICUBIC, fillcolor=(255, 255, 255)))


def settle(art, suit, value):
    """The face with its pips in their places, and what was done, in words; None if nothing
    needs to be."""
    found = pieces(art, suit, value)
    pips = [p for p in found if p["pip"]]
    if suit == "swords" and not posed(pips, value):
        pips = []
    if pips:
        at = [place(p, suit, value) for p in pips]
        xs, sx = lines([a[0] for a in at], W / 2, True)
        ys, sy = lines([a[1] for a in at], H / 2, False)
        off = max(max(abs(x - a[0]), abs(y - a[1])) for a, x, y in zip(at, xs, ys))
    if not pips or off > FAR:
        x0, y0, x1, y1 = game.ink_box(art)
        dx, dy = round((W - 1 - x0 - x1) / 2), round((H - 1 - y0 - y1) / 2)
        if max(abs(dx), abs(dy)) < TRUE:
            return None
        return moved(art, np.ones((H, W), bool), 0, 0, dx, dy, 0), f"moved whole by ({dx:+d}, {dy:+d})"
    leans = [a[2] if abs(a[2]) >= LEAN else 0.0 for a in at]
    if off < TRUE and max(map(abs, leans)) < LEANING:
        return None
    out = np.full_like(art, 255)
    for p in found:
        if not p["pip"]:
            out = np.minimum(out, moved(art, p["all"], 0, 0, sx, sy, 0))
    for p, a, x, y, lean in zip(pips, at, xs, ys, leans):
        out = np.minimum(out, moved(art, p["all"], a[0], a[1], x - a[0], y - a[1], lean))
    return out, f"pips off by {off:.0f} px at most, leaning by {max(map(abs, leans)):.1f} degrees at most"


def main(folder, check):
    for suit in SUITS:
        for value in range(2, 8):
            name = f"{suit}_{value:02d}"
            path = os.path.join(folder, name + ".jpg")
            art = np.asarray(Image.open(path).convert("RGB"))
            done = settle(art, suit, value)
            if done is None:
                continue
            print(f"{name}: {done[1]}")
            face = Image.fromarray(done[0])
            for label, look in game.LOOKS.items():
                bad = game.clean(face, value, look, as_laid=True)
                if bad:
                    print(f"{name}: the picture touches the {bad} in the {label} print")
            if not check:
                face.save(path, quality=92, optimize=True)


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--check"]
    if len(args) != 1:
        raise SystemExit(__doc__)
    main(args[0], "--check" in sys.argv)
