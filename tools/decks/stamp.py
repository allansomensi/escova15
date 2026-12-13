#!/usr/bin/env python3
"""Finds a library's stamp on the faces of a deck and lifts its ink off what it lies on.

    tools/decks/stamp.py <deck> <work dir> [face[:x,y] ...]

A library stamps each card of a pack it keeps, often across the picture. The stamp is one
rubber shape (stamps/<shape>.png, white where it inks, at the size of the restored scans)
and one ink, which holds back a set share of each colour of whatever it is laid on. So it
is found by its shape, however it was turned, and its ink is not painted over but taken
off: each point under it is given back the light the ink held, as much as it takes to be
again a colour of the ground it stands on; the lines and the tints under the stamp are
kept as they are.

Run on a deck, it looks for the stamp on the faces named (on all of them if none is; near
the point given after a face's name, where the stamp shows too little to be found alone),
prints where each lies, as the catalogue lists it under `stamp`, and writes
<work dir>/stamps/<face>.jpg: the place as it is, the stamp as found, and the place
without it. A face with a low score has no stamp, or one that was not found: look at it.
Needs Pillow and numpy.
"""
import os
import sys
import warnings

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import grid  # noqa: E402
import restore  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def shape_of(name):
    """A stamp's shape: true where it inks."""
    return np.asarray(Image.open(os.path.join(HERE, "stamps", name + ".png")).convert("L")) > 127


def turned(shape, deg):
    """The shape turned by `deg` degrees, as shares of ink."""
    im = Image.fromarray((shape * 255).astype(np.uint8)).rotate(deg, resample=Image.BILINEAR, expand=True)
    return np.asarray(im).astype(np.float32) / 255


def reddish(part):
    """Where a picture (floats) is of a red that may be a stamp's."""
    r, g, b = part[..., 0], part[..., 1], part[..., 2]
    return (r - np.maximum(g, b) > 0.05) & (np.abs(g - b) < 0.16) & (r > 0.45)


def find(part, shape, near=None, reach=40):
    """Where the stamp lies on a picture (floats): how well it was found (the share of its
    shape that is thin red ink), the degrees it is turned by, and the corner (x, y) of its
    turned shape. It is looked for low on the card, or within `reach` of the point `near`."""
    h, w = part.shape[:2]
    ink = reddish(part).astype(np.float32)
    # a field of red is picture, not stamp
    ink = ink * (restore.box(ink, 9) < 0.55)
    size = (h + 300, w + 300)
    seen = np.fft.rfft2(ink, size)

    def tried(deg):
        t = turned(shape, deg)
        k = restore.soft(t, 1)
        # red where the shape has none counts against it
        k = k - k.mean() * 0.6
        th, tw = k.shape
        c = np.fft.irfft2(seen * np.fft.rfft2(k[::-1, ::-1], size), size)
        c = c[th - 1 : th - 1 + h, tw - 1 : tw - 1 + w] / t.sum()
        ok = np.zeros_like(c, bool)
        if near:
            x0, y0 = int(near[0] - tw / 2), int(near[1] - th / 2)
            ok[max(y0 - reach, 0) : max(y0 + reach, 0), max(x0 - reach, 0) : max(x0 + reach, 0)] = True
        else:
            ok[int(h * 0.62) :, int(w * 0.15) : int(w * 0.75)] = True
        c = np.where(ok, c, -1)
        y, x = np.unravel_index(np.argmax(c), c.shape)
        return float(c[y, x]), deg, int(x), int(y)

    best = max(tried(deg) for deg in range(-30, 31, 3))
    return max([best] + [tried(best[1] + d) for d in (-2, -1, 1, 2)])


def placed(size, shape, deg, x, y):
    """The stamp's shape on a picture of `size` (height, width): turned, its corner at (x, y)."""
    t = turned(shape, deg) > 0.4
    h, w = size
    m = np.zeros(size, bool)
    y1, x1 = min(y + t.shape[0], h), min(x + t.shape[1], w)
    m[y:y1, x:x1] = t[: y1 - y, : x1 - x]
    return m


def ground(part, skip, r=12, step=4):
    """The tint each point of a picture (floats) stands on: the middle one of the colours
    around it, each at its brightest, the lines and what is under `skip` left out. White
    where there is too little around to tell."""
    h, w = part.shape[:2]
    tint = part / np.maximum(part.max(2, keepdims=True), 1e-3)
    tint = np.where(((part.max(2) < 0.45) | skip)[..., None], np.nan, tint)
    pad = np.pad(tint, ((r, r), (r, r), (0, 0)), constant_values=np.nan)
    around = np.stack([pad[r + dy : r + dy + h, r + dx : r + dx + w] for dy in range(-r, r + 1, step) for dx in range(-r, r + 1, step)])
    seen = (~np.isnan(around[..., 0])).sum(0)
    with warnings.catch_warnings():
        # where nothing is seen, the middle of nothing: white, below
        warnings.simplefilter("ignore", RuntimeWarning)
        mid = np.nanmedian(around, 0)
    return np.where((seen >= 6)[..., None], mid, 1.0).astype(np.float32)


def lift(art, shape, ink, deg, x, y, margin=18, band=8, fit=0.07, most=1.3):
    """The picture (8-bit) without the stamp that lies on it turned by `deg`, its corner at
    (x, y). `ink` is what the stamp's ink holds back of red, green and blue, beside the one
    it holds back most.

    Within `band` pixels of the shape, and wherever bare paper is pink, each point is made
    lighter, as an ink up to `most` thick would have darkened it, until it is a mix of
    black, white and the tint of its ground: the least that makes it one to within `fit`,
    and nothing if it cannot be one. Reds on a red ground are left alone: the stamp does
    not show there. What is still redder than its ground, in pieces too small to be
    picture, is the stamp's thickest ink, and is filled in from around."""
    ink = np.asarray(ink, np.float32)
    h, w = art.shape[:2]
    th, tw = turned(shape, deg).shape
    x0, y0, x1, y1 = max(x - margin, 0), max(y - margin, 0), min(x + tw + margin, w), min(y + th + margin, h)
    part = art[y0:y1, x0:x1].astype(np.float32) / 255
    m = placed((h, w), shape, deg, x, y)[y0:y1, x0:x1].astype(np.float32)
    near = restore.box(m, band) > 0
    tint = ground(part, restore.box(m, 3) > 0)
    plain = (tint.max(2) - tint.min(2)) < 0.1
    red = (tint[..., 0] - tint[..., 1] > 0.3) & (tint[..., 0] - tint[..., 2] > 0.3)
    tt, tw_ = (tint * tint).sum(2), tint.sum(2)
    det = np.maximum(tt * 3.0 - tw_ * tw_, 1e-4)
    best = np.full(part.shape[:2], 9.0, np.float32)
    thick = np.zeros(part.shape[:2], np.float32)
    first = None
    for tau in np.arange(0, most + 0.01, 0.05):
        u = np.minimum(part * np.exp(tau * ink), 1.08)
        # the nearest mix of black, white and the tint: how much of the tint, how much white
        ut, uw = (u * tint).sum(2), u.sum(2)
        a = (ut * 3.0 - uw * tw_) / det
        b = (uw * tt - ut * tw_) / det
        both = ~plain & (a >= 0) & (b >= 0)
        alone = ~plain & ~both & (a >= 0)
        mix = np.where(
            both[..., None],
            a[..., None] * tint + b[..., None],
            np.where(alone[..., None], np.clip(ut / tt, 0, None)[..., None] * tint, np.clip(uw / 3.0, 0, None)[..., None]),
        )
        miss = np.sqrt(((u - mix) ** 2).sum(2)) / np.maximum(np.sqrt((u * u).sum(2)), 0.25)
        if first is None:
            first = miss
        # of two that fit as well, the thinner ink
        cost = miss + 0.012 * tau
        better = cost < best
        best = np.where(better, cost, best)
        thick = np.where(better, tau, thick)
    pink = (part[..., 0] - part[..., 1] > 0.05) & plain
    take = (near | pink) & (best - 0.012 * thick < fit) & ~red & (thick > 0) & (first > 0.03)
    out = np.clip(part * np.exp(np.where(take, thick, 0)[..., None] * ink), 0, 1)
    # on bare paper what is left of it is a grey shadow: paper again, the lines kept
    out = np.where((take & plain)[..., None], np.clip((out - 0.35) / 0.4, 0, 1), out)
    done = art.copy()
    done[y0:y1, x0:x1] = (out * 255 + 0.5).astype(np.uint8)
    # its thickest ink
    hi, lo = out.max(2), out.min(2)
    line = (hi < 0.34) & (hi - lo < 0.2)
    redder = (out[..., 0] / np.maximum(out[..., 1], 0.02) > 1.3 * tint[..., 0] / np.maximum(tint[..., 1], 0.02)) & (out[..., 0] - out[..., 1] > 0.1)
    left = redder & ~red & ~line & ((restore.box(m, 5) > 0) | plain)
    groups, count = grid.label(left)
    sizes = np.bincount(groups[left], minlength=count + 1)
    left &= sizes[groups] <= 90
    left = (restore.box(left.astype(np.float32), 1) > 0.1) & ~line
    hole = np.zeros((h, w), bool)
    hole[y0:y1, x0:x1] = left
    return restore.heal(done, hole)


def main(deck, work, wanted):
    from catalogue import DECKS, faces

    how = DECKS[deck]["stamp"]
    shape = shape_of(how["shape"])
    os.makedirs(os.path.join(work, "stamps"), exist_ok=True)
    near = dict((a.split(":") + [None])[:2] for a in wanted)
    for name, _, _ in faces():
        kept = os.path.join(work, "restored", name + ".npy")
        if (near and name not in near) or not os.path.exists(kept):
            continue
        art = np.load(kept)
        part = art.astype(np.float32) / 255
        at = near.get(name)
        score, deg, x, y = find(part, shape, tuple(int(v) for v in at.split(",")) if at else None)
        print(f'"{name}": ({deg}, {x}, {y}),  # found to {score:.2f}', flush=True)
        done = lift(art, shape, how["ink"], deg, x, y)
        th, tw = turned(shape, deg).shape
        h, w = art.shape[:2]
        box = (max(x - 40, 0), max(y - 40, 0), min(x + tw + 40, w), min(y + th + 40, h))
        seen = part * 0.5 + 0.5
        seen[placed((h, w), shape, deg, x, y)] = (0.1, 0.3, 1)
        seen = (seen * 255).astype(np.uint8)
        parts = [Image.fromarray(a).crop(box) for a in (art, seen, done)]
        out = Image.new("RGB", (parts[0].width * 3 + 8, parts[0].height), (255, 255, 255))
        for i, p in enumerate(parts):
            out.paste(p, (i * (p.width + 4), 0))
        out.resize((out.width * 2, out.height * 2), Image.LANCZOS).save(os.path.join(work, "stamps", name + ".jpg"), quality=90)


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
