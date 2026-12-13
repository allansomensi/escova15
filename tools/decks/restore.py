"""Restores the scan of an antique playing card for the game: straightens it on its printed
frame, cleans the paper to white, brings the inks back, takes the frame and the corner
numbers away (the game prints its own) and lays the picture out on a 640x1000 face.

Used by build.py. Needs Pillow and numpy.
"""
import math

import numpy as np
from PIL import Image

import grid

OUT_W, OUT_H = 640, 1000


# How the inks are brought back unless a deck says otherwise (stencilled colours on smooth
# cream paper): the least white channel at which paper begins and ends turning white, how
# lonely a speck is, the gain in colour and in depth, how deep a wash as pale as the
# paper is laid again (pale_wash; 0 leaves it to turn white with the paper), and how far
# from the paper's own hue a point may be and still be paper: the most that what it keeps
# of the paper's red, green and blue may differ (0: its hue is not looked at, and a wash as
# light as the paper, grey-blue, lilac, pale green or tan, passes for paper and turns white
# with it; with it given, a point twice as far is of a wash, and stays however pale), and
# what, of all that is then kept, is a stain all the same: the most cells (grid.CELL pixels
# square) that a pale piece may cover which touches nothing darker.
TONE = dict(white0=0.80, white1=0.93, speck=0.10, sat=1.30, black=0.10, gamma=1.10, wash=0.0, tint=0.0, stain=60)


def box(a, r):
    """Box blur of a 2D array, radius r, edges repeated."""
    if r <= 0:
        return a
    for axis in (0, 1):
        pad = [(0, 0), (0, 0)]
        pad[axis] = (r + 1, r)
        c = np.cumsum(np.pad(a, pad, mode="edge"), axis=axis, dtype=np.float64)
        n = a.shape[axis]
        if axis == 0:
            a = (c[2 * r + 1 : 2 * r + 1 + n] - c[:n]) / (2 * r + 1)
        else:
            a = (c[:, 2 * r + 1 : 2 * r + 1 + n] - c[:, :n]) / (2 * r + 1)
    return a.astype(np.float32)


def soft(a, r):
    """Close to a Gaussian blur: three box blurs."""
    for _ in range(3):
        a = box(a, r)
    return a


def clusters(idx, gap=3):
    """Runs of neighbouring indices, as (first, last)."""
    out = []
    for i in idx:
        if out and i - out[-1][1] <= gap:
            out[-1][1] = i
        else:
            out.append([i, i])
    return out


def thin_lines(profile, lo, hi, level, clear=9):
    """Centres of thin dark lines in a 1D profile of dark shares, between lo and hi."""
    n = len(profile)
    idx = [i for i in range(max(lo, clear), min(hi, n - clear)) if profile[i] > level]
    found = []
    for a, b in clusters(idx):
        if b - a > 14:
            continue
        if profile[max(a - clear, 0)] < level * 0.45 and profile[min(b + clear, n - 1)] < level * 0.45:
            w = profile[a : b + 1]
            found.append(float((np.arange(a, b + 1) * w).sum() / w.sum()))
    return found


def strongest(profile, lo, hi, least=0.25):
    """The centre of the darkest thin line of a profile between lo and hi, if it is dark over
    `least` of its length."""
    lo, hi = max(int(lo), 0), min(int(hi), len(profile))
    if hi <= lo:
        return None
    i = lo + int(np.argmax(profile[lo:hi]))
    if profile[i] < least:
        return None
    a, b = max(i - 7, 0), min(i + 8, len(profile))
    w = np.clip(profile[a:b] - profile[i] * 0.3, 0, None)
    return float((np.arange(a, b) * w).sum() / w.sum())


# Where a deck prints its frame: how far from the scan's sides its upright rules may be, and
# how far from its ends the level ones, as shares of the width and of the height.
FRAME = dict(side=(0.05, 0.15), end=(0.04, 0.095))


def frame_of(lum, paper, where=None):
    """The printed frame: (left, top, right, bottom), or None. Each rule is looked for where
    the deck prints it (`where`, as FRAME), as a thin dark line first and, failing that, as
    the darkest one."""
    (s0, s1), (e0, e1) = (where or FRAME)["side"], (where or FRAME)["end"]
    h, w = lum.shape
    dark = (lum < 0.68 * paper).astype(np.float32)
    cols = dark[int(h * 0.2) : int(h * 0.8)].mean(0)
    xs = thin_lines(cols, int(w * s0), int(w * (1 - s0)), 0.45)
    left = [x for x in xs if w * s0 < x < w * s1]
    right = [x for x in xs if w * (1 - s1) < x < w * (1 - s0)]
    l = left[0] if left else strongest(cols, w * s0, w * s1)
    r = right[-1] if right else strongest(cols, w * (1 - s1), w * (1 - s0))
    if l is None or r is None:
        # worn rules, or leaning ones: paler ink counts, over a shorter run, which a lean
        # smears less
        mid = (lum < 0.78 * paper)[int(h * 0.4) : int(h * 0.6)].astype(np.float32).mean(0)
        l = strongest(mid, w * s0, w * s1, 0.15) if l is None else l
        r = strongest(mid, w * (1 - s1), w * (1 - s0), 0.15) if r is None else r
    # a rule too worn to find stands as far from its side as the one across
    l, r = (w - r if l is None and r else l), (w - l if r is None and l else r)
    if l is None or r is None:
        return None
    rows = dark[:, int(l + 12) : int(r - 12)].mean(1)
    ys = thin_lines(rows, int(h * (e0 - 0.01)), int(h * (1.01 - e0)), 0.3)
    top = [y for y in ys if h * e0 < y < h * e1]
    bottom = [y for y in ys if h * (1 - e1) < y < h * (1 - e0)]
    t = top[0] if top else strongest(rows, h * e0, h * e1)
    b = bottom[-1] if bottom else strongest(rows, h * (1 - e1), h * (1 - e0))
    t, b = (h - b if t is None and b else t), (h - t if b is None and t else b)
    if t is None or b is None:
        return None
    return l, t, r, b


def restore(src, tone=None, where=None, dry=()):
    """The scan `src` straightened and cleaned, as floats (0 to 1) on white paper, with its
    printed frame (left, top, right, bottom) and how far it leaned, in degrees. `tone`
    changes TONE, `where` says where the frame is looked for (FRAME) and `dry` lists the
    boxes (x0, y0, x1, y1) where no pale wash is laid again."""
    img = Image.open(src)
    if img.mode != "RGB":
        # a scan cut out of its background: what is cut away is paper
        cut = np.asarray(img.convert("RGBA")).astype(np.float32) / 255
        there = cut[..., 3] > 0.5
        tone_of = np.median(cut[..., :3][there & (cut[..., :3].mean(2) > 0.7)], axis=0)
        img = Image.fromarray((np.where(there[..., None], cut[..., :3], tone_of) * 255 + 0.5).astype(np.uint8))
        # and the card is what is left
        ys, xs = np.nonzero(there.mean(1) > 0.5)[0], np.nonzero(there.mean(0) > 0.5)[0]
        img = img.crop((int(xs[0]), int(ys[0]), int(xs[-1]) + 1, int(ys[-1]) + 1))
    a = np.asarray(img).astype(np.float32) / 255
    lum = a.mean(2)
    bright = lum > 0.7
    paper_rgb = np.median(a[bright], axis=0)
    paper = float(paper_rgb.mean())
    frame = frame_of(lum, paper, where)
    if frame is None:
        raise SystemExit(f"no frame found in {src}")
    lean = 0.0
    src_img = img
    for _ in range(3):
        q = np.clip(a / paper_rgb, 0, 1)
        ln = frame_lines(q, frame, reach=22)
        # the sides say how the card leans: x grows down a side that leans left at the top
        more = math.degrees(math.atan((ln["l"][1] + ln["r"][1]) / 2))
        if abs(more) < 0.04:
            break
        lean += more
        img = src_img.rotate(-lean, resample=Image.BICUBIC, fillcolor=tuple(int(v * 255) for v in paper_rgb))
        a = np.asarray(img).astype(np.float32) / 255
        lum = a.mean(2)
        frame = frame_of(lum, paper, where) or frame
    l, t, r, b = frame

    # ── the paper: its tone at every point, from the paper around ──
    k = dict(TONE, **(tone or {}))
    chroma = np.abs(a - a.mean(2, keepdims=True)).max(2)
    paper_chroma = float(np.abs(paper_rgb - paper_rgb.mean()).max())
    is_paper = (lum > 0.82 * paper) & (np.abs(chroma - paper_chroma) < 0.06)
    if k["tint"]:
        # as light as the paper and with as much colour, but of another hue: a thin wash
        sm = np.stack([soft(a[..., c], 2) for c in range(3)], -1) / paper_rgb
        is_paper &= sm.max(2) - sm.min(2) < k["tint"]
    is_paper = is_paper.astype(np.float32)
    near = soft(is_paper, 12)
    wide = soft(is_paper, 45)
    field = np.empty_like(a)
    for c in range(3):
        n = soft(a[..., c] * is_paper, 12)
        wd = soft(a[..., c] * is_paper, 45)
        local = np.where(near > 0.08, n / np.maximum(near, 1e-4), np.where(wide > 0.02, wd / np.maximum(wide, 1e-4), paper_rgb[c]))
        field[..., c] = local
    n = np.clip(a / np.maximum(field, 0.2), 0, 1.2)

    # ── the inks ──
    n = np.clip(n, 0, 1)
    # paper to white: by its least white channel, so pale tints stay
    low = n.min(2)
    whiten = np.clip((low - k["white0"]) / (k["white1"] - k["white0"]), 0, 1)
    whiten = whiten * whiten * (3 - 2 * whiten)
    if k["tint"]:
        # but for the washes: of another hue than the paper, they stay however pale
        sm = np.stack([soft(n[..., c], 1) for c in range(3)], -1)
        keep = np.clip((sm.max(2) - sm.min(2)) / k["tint"] - 1, 0, 1)
        whiten = whiten * (1 - keep * keep * (3 - 2 * keep))
        # a wash is laid on a piece of the picture, up to its lines; a small pale piece that
        # touches none of them is foxing, or a drop that fell beside
        h, w = low.shape
        hh, ww = -(-h // grid.CELL), -(-w // grid.CELL)

        def cells_of(m):
            pad = np.zeros((hh * grid.CELL, ww * grid.CELL), bool)
            pad[:h, :w] = m
            return pad.reshape(hh, grid.CELL, ww, grid.CELL).any((1, 3))

        kept = cells_of(whiten < 0.5)
        groups, count = grid.label(kept)
        size = np.bincount(groups.ravel(), minlength=count + 1)
        deep = np.bincount(groups[cells_of(low < 0.6)], minlength=count + 1)
        stain = grid.grown(kept & (size[groups] <= k["stain"]) & (deep[groups] == 0), 1)
        whiten = np.where(np.repeat(np.repeat(stain, grid.CELL, 0), grid.CELL, 1)[:h, :w], 1.0, whiten)
    # specks: marks with almost nothing around them
    mark = (low < k["white1"]).astype(np.float32)
    strong = (low < k["white0"] - 0.1).astype(np.float32)
    lonely = (box(mark, 5) < k["speck"]) & (box(strong, 9) < 0.012)
    whiten = np.where(lonely, 1.0, whiten)
    # depth and colour
    g = n.mean(2, keepdims=True)
    n = g + (n - g) * k["sat"]
    n = np.clip((n - k["black"]) / (1 - k["black"]), 0, 1) ** k["gamma"]
    n = n + (1 - n) * whiten[..., None]
    n = np.clip(n, 0, 1)
    if k["wash"]:
        # the engraving alone, under the wash laid again
        where_, tone_ = pale_wash(a, paper_rgb, k["wash"])
        for x0, y0, x1, y1 in dry:
            where_[y0:y1, x0:x1] = 0
        n = n + (n.max(2, keepdims=True) * tone_ - n) * where_[..., None]
    return n, (l, t, r, b), lean


def deepen(n, sat=1.0, black=0.0, gamma=1.0, lone=0):
    """The cleaned picture `n` with stronger colours: `sat` times as far from grey, what is
    darker than `black` made black, and the tones between bent by `gamma`. White stays
    white, so nothing that was cleaned away comes back; and the small marks left far from
    the rest of the picture, which would show once deepened, are taken away first: those
    with fewer than `lone` inked pixels within 16 of them."""
    if lone:
        inked = (n.min(2) < 0.85).astype(np.float32)
        n = np.where((box(inked, 16) * 33 * 33 >= lone)[..., None], n, 1.0)
    g = n.mean(2, keepdims=True)
    n = np.clip(g + (n - g) * sat, 0, 1)
    return np.clip((n - black) / (1 - black), 0, 1) ** gamma


def reached(free):
    """The cells of the 2D mask `free` that can be reached from its edge through free cells
    (4 neighbours)."""
    out = np.zeros_like(free)
    out[0], out[-1], out[:, 0], out[:, -1] = free[0], free[-1], free[:, 0], free[:, -1]
    while True:
        more = out.copy()
        more[1:] |= out[:-1]
        more[:-1] |= out[1:]
        more[:, 1:] |= out[:, :-1]
        more[:, :-1] |= out[:, 1:]
        more &= free
        # runs along rows and columns at once, so a few passes go a long way
        more = sweep(more, free)
        if (more == out).all():
            return out
        out = more


def sweep(seed, free):
    """`seed` spread along the rows and the columns of `free`, as far as free cells go."""
    out = seed
    for axis in (0, 1):
        for back in (False, True):
            s, f = (out, free) if not back else (np.flip(out, axis), np.flip(free, axis))
            s, f = np.moveaxis(s, axis, 0), np.moveaxis(f, axis, 0)
            # the last blocked row before each one: reached if a seed lies after it
            idx = np.arange(s.shape[0])[:, None]
            wall = np.maximum.accumulate(np.where(~f, idx, -1), axis=0)
            last = np.maximum.accumulate(np.where(s, idx, -1), axis=0)
            got = np.moveaxis(f & (last > wall), 0, axis)
            out = out | (np.flip(got, axis) if back else got)
    return out


def pale_wash(a, paper_rgb, depth, cell=4, least=60):
    """Where a wash hardly darker than the paper lies on the scan `a`, and the tone to lay
    over each point of it: the gold put by hand on the coins of an old pack, the yellow of a
    sleeve, which turn white with the paper when the paper is cleaned. Point by point such a
    wash cannot be told from paper; over a few pixels it can, by the blue it takes from the
    paper, and it covers whole pieces: at least `least` cells of `cell` pixels. Each piece
    keeps its own hue, all at one `depth`: how much of the paper's blue is taken."""
    rel = a / paper_rgb
    red = np.maximum(soft(rel[..., 0], 2), 0.05)
    green, blue = soft(rel[..., 1], 2) / red, soft(rel[..., 2], 2) / red
    pale = soft(np.abs(rel - rel.mean(2, keepdims=True)).max(2), 2) < 0.2
    # yellow: a little of the green gone and over twice as much of the blue (a tan takes
    # nearly as much of both, and is left alone); skin takes less
    hue = (green > 0.89) & (green < 1.0) & (blue > 0.68) & (1 - blue > 2.0 * (1 - green)) & pale
    sure, maybe = hue & (blue < 0.90), hue & (blue < 0.94)
    h, w = sure.shape
    hh, ww = h // cell, w // cell

    def cells_of(m):
        return m[: hh * cell, : ww * cell].reshape(hh, cell, ww, cell).mean((1, 3))

    def spread(m):
        full = np.zeros((h, w), bool)
        full[: hh * cell, : ww * cell] = np.repeat(np.repeat(m, cell, 0), cell, 1)
        return full

    cells = cells_of(sure) > 0.5
    line = box((rel.mean(2) < 0.75).astype(np.float32), 1) > 0.2
    # the pieces: without the threads that join them to what is not wash
    core = box(cells.astype(np.float32), 1) > 0.99
    where_, tone = np.zeros((h, w), bool), np.ones((h, w, 3), np.float32)
    plain = cells_of(pale & (blue < 1.02)) > 0.5
    for group in components(core):
        if len(group) < least:
            continue
        piece = np.zeros_like(cells)
        ys, xs = zip(*group)
        piece[list(ys), list(xs)] = True
        piece = box(piece.astype(np.float32), 1) > 0.01
        # with its holes, where the wash is thin or the engraving dense, but not what it
        # goes around in another colour
        y0, y1, x0, x1 = max(min(ys) - 2, 0), min(max(ys) + 3, hh), max(min(xs) - 2, 0), min(max(xs) + 3, ww)
        part = piece[y0:y1, x0:x1]
        outside = np.zeros_like(part)
        stack = [(y, x) for y in range(part.shape[0]) for x in (0, part.shape[1] - 1)] + [(y, x) for x in range(part.shape[1]) for y in (0, part.shape[0] - 1)]
        while stack:
            y, x = stack.pop()
            if 0 <= y < part.shape[0] and 0 <= x < part.shape[1] and not part[y, x] and not outside[y, x]:
                outside[y, x] = True
                stack += [(y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)]
        piece[y0:y1, x0:x1] |= ~outside & plain[y0:y1, x0:x1]
        # whole inside, and to the edge of the wash itself around
        grown = box(piece.astype(np.float32), 1)
        here = spread(grown > 0.99) | (spread(grown > 0.01) & maybe)
        # a piece drawn inside a closed line, as a coin is, fills it and stops at it
        ys, xs = np.nonzero(here)
        y0, y1, x0, x1 = max(ys.min() - 8, 0), min(ys.max() + 9, h), max(xs.min() - 8, 0), min(xs.max() + 9, w)
        within = ~reached(~line[y0:y1, x0:x1])
        if (here[y0:y1, x0:x1] & within).sum() > 0.9 * here.sum() and here.sum() > 0.8 * within.sum():
            here[y0:y1, x0:x1] = within
        light = here & sure
        if light.sum() < 50:
            continue
        light &= rel.mean(2) > np.quantile(rel.mean(2)[light], 0.5)
        tint = np.median(rel[light], axis=0)
        tint = tint / tint.max()
        tone[here] = 1 - (1 - tint) * depth / max(1 - float(tint.min()), 0.02)
        where_ |= here
    return np.clip(soft(where_.astype(np.float32), 1), 0, 1), np.clip(tone, 0, 1)


def fit_line(pos, val):
    """A line through (pos, val), val = a + k * pos, that ignores the points that stray."""
    pos, val = np.array(pos, dtype=np.float64), np.array(val, dtype=np.float64)
    if len(pos) < 3:
        return (float(np.median(val)) if len(val) else 0.0), 0.0
    keep = np.abs(val - np.median(val)) < 12
    for _ in range(3):
        if keep.sum() < 3:
            return float(np.median(val)), 0.0
        k, a = np.polyfit(pos[keep], val[keep], 1)
        keep = np.abs(val - (a + k * pos)) < 2.5
    if abs(k) > 0.03:
        return float(np.median(val)), 0.0
    return float(a), float(k)


def frame_lines(n, frame, reach=14):
    """The four rules of the frame as lines: x = a + k*y for the sides, y = a + k*x for the
    top and bottom, each fitted to the rule where it shows."""
    l, t, r, b = frame
    low = n.min(2)
    chroma = n.max(2) - low
    ink = ((low < 0.62) & (chroma < 0.35)).astype(np.float32)
    h, w = low.shape
    lines = {}
    for name, x in (("l", l), ("r", r)):
        pos, val = [], []
        for y0 in np.linspace(t + 20, b - 20, 16)[:-1]:
            y0 = int(y0)
            y1 = int(y0 + (b - t - 40) / 16)
            a0, a1 = max(int(x - reach), 0), min(int(x + reach + 1), w)
            prof = ink[y0:y1, a0:a1].mean(0)
            if prof.max() > 0.45:
                pos.append((y0 + y1) / 2)
                val.append(float((np.arange(a0, a1) * prof).sum() / prof.sum()))
        lines[name] = fit_line(pos, val) if pos else (x, 0.0)
    for name, y in (("t", t), ("b", b)):
        pos, val = [], []
        for x0 in np.linspace(l + 20, r - 20, 24)[:-1]:
            x0 = int(x0)
            x1 = int(x0 + (r - l - 40) / 24)
            a0, a1 = max(int(y - reach), 0), min(int(y + reach + 1), h)
            prof = ink[a0:a1, x0:x1].mean(1)
            if prof.max() > 0.45:
                pos.append((x0 + x1) / 2)
                val.append(float((np.arange(a0, a1) * prof).sum() / prof.sum()))
        lines[name] = fit_line(pos, val) if pos else (y, 0.0)
    return lines


def components(mask):
    """Connected groups of True cells (8 neighbours) of a small 2D mask: lists of (y, x)."""
    h, w = mask.shape
    seen = np.zeros_like(mask, dtype=bool)
    out = []
    for y in range(h):
        for x in range(w):
            if mask[y, x] and not seen[y, x]:
                stack, group = [(y, x)], []
                seen[y, x] = True
                while stack:
                    cy, cx = stack.pop()
                    group.append((cy, cx))
                    for ny in (cy - 1, cy, cy + 1):
                        for nx in (cx - 1, cx, cx + 1):
                            if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                                seen[ny, nx] = True
                                stack.append((ny, nx))
                out.append(group)
    return out


def art_only(n, frame, zone=(0.19, 0.085), specks=0, numbered=True, bits=0):
    """The picture alone: the frame and the corner numbers taken away (unless the face is not
    `numbered`: what lies in its corners is picture), and the specks: ink with next to
    nothing around it and, where `specks` is given, any marks standing together away from
    the rest that cover no more than that many cells (grid.CELL pixels square); where `bits`
    is given, also any mark of no more than that many cells that touches nothing, however
    near the picture it lies."""
    n = n.copy()
    l, t, r, b = frame
    h, w = n.shape[:2]
    ln = frame_lines(n, frame)
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    xl = ln["l"][0] + ln["l"][1] * yy
    xr = ln["r"][0] + ln["r"][1] * yy
    yt = ln["t"][0] + ln["t"][1] * xx
    yb = ln["b"][0] + ln["b"][1] * xx
    inked = n.min(2) < 0.8

    def reach_of(dist, along):
        """How far a rule's ink reaches inwards from its middle (dist: pixels inwards)."""
        m = 4.0
        for d in range(2, 13):
            band = (dist >= d - 0.5) & (dist < d + 0.5) & along
            if band.sum() == 0 or inked[band].mean() < 0.06:
                break
            m = d + 1.0
        return m + 2.0

    rows_mid = (yy > t + 40) & (yy < b - 40)
    cols_mid = (xx > l + 40) & (xx < r - 40)
    ml, mr = reach_of(xx - xl, rows_mid), reach_of(xr - xx, rows_mid)
    mt, mb = reach_of(yy - yt, cols_mid), reach_of(yb - yy, cols_mid)
    n[(xx < xl + ml) | (xx > xr - mr) | (yy < yt + mt) | (yy > yb - mb)] = 1.0
    n[(xx < l - 8) | (xx > r + 8) | (yy < t - 8) | (yy > b + 8)] = 1.0
    # the numbers: black marks that lie wholly in a corner
    zw, zh = int((r - l) * zone[0]), int((b - t) * zone[1])
    low = n.min(2)
    chroma = n.max(2) - low
    for corner in ("tl", "br") if numbered else ():
        if corner == "tl":
            x0, y0 = int(l + ml), int(t + mt)
            x1, y1 = x0 + zw, y0 + zh
        else:
            x1, y1 = int(r - mr) + 1, int(b - mb) + 1
            x0, y0 = x1 - zw, y1 - zh
        sub = low[y0:y1, x0:x1] < 0.7
        hh, ww = sub.shape
        for group in components(sub):
            ys = np.array([g[0] for g in group])
            xs = np.array([g[1] for g in group])
            # a mark that reaches the open sides of the corner belongs to the picture
            if corner == "tl" and (xs.max() >= ww - 1 or ys.max() >= hh - 1):
                continue
            if corner == "br" and (xs.min() <= 0 or ys.min() <= 0):
                continue
            # and so does one that is coloured: the numbers are black
            if len(group) > 12 and float(np.median(chroma[y0 + ys, x0 + xs])) > 0.22:
                continue
            ya, yb_, xa, xb = max(ys.min() - 3, 0), min(ys.max() + 4, hh), max(xs.min() - 3, 0), min(xs.max() + 4, ww)
            n[y0 + ya : y0 + yb_, x0 + xa : x0 + xb] = 1.0
    # specks: ink with next to nothing around it
    ink = (n.min(2) < 0.8).astype(np.float32)
    lonely = (ink > 0) & ((box(ink, 20) < 0.014) | (box(ink, 30) < 0.02))
    n[lonely] = 1.0
    if specks:
        # marks, and the marks around them, that come to very little: dirt
        low = n.min(2) < 0.843
        hh, ww = -(-h // grid.CELL), -(-w // grid.CELL)
        pad = np.zeros((hh * grid.CELL, ww * grid.CELL), bool)
        pad[:h, :w] = low
        cells = pad.reshape(hh, grid.CELL, ww, grid.CELL).any((1, 3))
        groups, count = grid.label(grid.grown(cells, 5))
        total = np.bincount(groups[cells], minlength=count + 1)
        dirt = grid.grown(cells & (total[groups] <= specks), 1)
        n[np.repeat(np.repeat(dirt, grid.CELL, 0), grid.CELL, 1)[:h, :w]] = 1.0
    if bits:
        # stains beside the picture: paler than its lines, and joined to none of them
        low = n.min(2) < 0.92
        hh, ww = -(-h // grid.CELL), -(-w // grid.CELL)
        pad = np.zeros((hh * grid.CELL, ww * grid.CELL), bool)
        pad[:h, :w] = low
        cells = pad.reshape(hh, grid.CELL, ww, grid.CELL).any((1, 3))
        groups, count = grid.label(grid.grown(cells, 1))
        total = np.bincount(groups[cells], minlength=count + 1)
        dirt = grid.grown(cells & (total[groups] <= bits), 1)
        n[np.repeat(np.repeat(dirt, grid.CELL, 0), grid.CELL, 1)[:h, :w]] = 1.0
    return n


def heal(art, hole):
    """The picture (8-bit) with the pixels of `hole` filled in from those around them."""
    ys, xs = np.nonzero(hole)
    if len(ys) == 0:
        return art
    y0, y1, x0, x1 = max(ys.min() - 3, 0), ys.max() + 4, max(xs.min() - 3, 0), xs.max() + 4
    a = art[y0:y1, x0:x1].astype(np.float32)
    known = ~hole[y0:y1, x0:x1]
    while not known.all():
        k = known.astype(np.float32)
        total, count = np.zeros_like(a), np.zeros(known.shape, np.float32)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if dy or dx:
                    total += np.roll(a * k[..., None], (dy, dx), (0, 1))
                    count += np.roll(k, (dy, dx), (0, 1))
        edge = ~known & (count > 0)
        if not edge.any():
            break
        a[edge] = total[edge] / count[edge][:, None]
        known |= edge
    out = art.copy()
    out[y0:y1, x0:x1] = (a + 0.5).astype(np.uint8)
    return out


def stamp_ink(part, pale=False):
    """Where a picture (floats) is the vermilion of a library's stamp: a red brighter and
    purer than the reds a card is printed or painted with. `pale` takes its faint edges too,
    which are the pink of nothing else low on a card."""
    r, g, b = part[..., 0], part[..., 1], part[..., 2]
    ink = (r > 0.62) & (r - g > 0.3) & (r - b > 0.3) & (np.abs(g - b) < 0.2)
    if pale:
        ink |= (r > 0.72) & (r - np.maximum(g, b) > 0.035) & (np.abs(g - b) < 0.1)
    return ink


def mend(art, x0, y0, x1, y1, what):
    """The picture (8-bit) with one kind of mark taken out of a box and the place healed
    from around it. `what`: "grey" for dark ink with no colour (a number over a coloured
    ground), "red" for pale red ink,
    "stamp" for the bright red ink of a library's stamp ("bleach" takes
    that ink out of a box with no other red in it without healing: what shows through it
    is kept, for a stamp over fine lines),
    "rust" for the light brown of foxing (beside a picture that has none
    of it), "white" for bare paper (a flake in a colour), "odd" for
    whatever is not the colour of most of the box (lettering on a plain ground). Or a box
    (x0, y0, x1, y1) of plain ground, to lay over the whole of the first as a pattern: for a
    large flake. Or such a box and "v" or "h", to lay it upside down or left to right: the
    other end of a piece that is the same both ways, as the rim of a coin."""
    if not isinstance(what, str):
        sx0, sy0, sx1, sy1 = what[:4]
        ground = art[sy0:sy1, sx0:sx1]
        if len(what) > 4:
            ground = ground[::-1] if what[4] == "v" else ground[:, ::-1]
        else:
            # mirrored at its edges, so it repeats without a seam
            ground = np.concatenate([ground, ground[::-1]], 0)
            ground = np.concatenate([ground, ground[:, ::-1]], 1)
        ys = np.arange(y1 - y0) % ground.shape[0]
        xs = np.arange(x1 - x0) % ground.shape[1]
        out = art.copy()
        out[y0:y1, x0:x1] = ground[ys][:, xs]
        return out
    part = art[y0:y1, x0:x1].astype(np.float32) / 255
    hi, lo = part.max(2), part.min(2)
    if what == "bleach":
        # the ink lets the red of what it lies on through: light for paper, dark for a line
        r, g, b = part[..., 0], part[..., 1], part[..., 2]
        ink = stamp_ink(part, pale=True) | ((r > 0.4) & (r - g > 0.2) & (r - b > 0.2))
        light = np.clip((r - 0.62) / 0.2, 0, 1)[..., None]
        under = np.array([0.3, 0.24, 0.18], np.float32) * (1 - light) + light
        out = art.copy()
        out[y0:y1, x0:x1][ink] = (under[ink] * 255 + 0.5).astype(np.uint8)
        return out
    if what == "grey":
        pick = (hi - lo < 0.2) & (hi < 0.8)
    elif what == "red":
        pick = (part[..., 0] - np.maximum(part[..., 1], part[..., 2]) > 0.06) & (np.abs(part[..., 1] - part[..., 2]) < 0.18)
    elif what == "stamp":
        pick = stamp_ink(part, pale=True)
    elif what == "rust":
        pick = (part[..., 0] - part[..., 2] > 0.08) & (part[..., 0] >= part[..., 1]) & (lo > 0.45)
    elif what == "white":
        pick = lo > 0.86
    elif what == "odd":
        most = np.median(part.reshape(-1, 3), axis=0)
        pick = np.abs(part - most).max(2) > 0.2
    else:
        raise ValueError(what)
    wide = box(pick.astype(np.float32), 2) > 0.02
    hole = np.zeros(art.shape[:2], bool)
    hole[y0:y1, x0:x1] = wide
    return heal(art, hole)


def graft(art, x0, y0, x1, y1, other, sx0, sy0, fade=0):
    """The picture (8-bit) with a box of it taken from `other`, the picture of another face
    of the pack, where that begins at (sx0, sy0): for a piece torn off or lost that another
    card has whole. Over the last `fade` rows of the box it passes little by little into
    what was there, so that a blade or a staff runs on without a step."""
    piece = other[sy0 : sy0 + y1 - y0, sx0 : sx0 + x1 - x0].astype(np.float32)
    keep = np.ones(y1 - y0, np.float32)
    if fade:
        keep[-fade:] = 1 - np.arange(1, fade + 1, dtype=np.float32) / (fade + 1)
    keep = keep[:, None, None]
    out = art.copy()
    out[y0:y1, x0:x1] = (piece * keep + art[y0:y1, x0:x1] * (1 - keep) + 0.5).astype(np.uint8)
    return out


def ink_box(rgb8):
    """The box of the picture, as the game finds it: rows and columns with three inked
    pixels or more. (x0, y0, x1, y1), inclusive."""
    inked = rgb8.min(2) < 215
    cols, rows = inked.sum(0), inked.sum(1)
    xs, ys = np.nonzero(cols >= 3)[0], np.nonzero(rows >= 3)[0]
    if len(xs) == 0 or len(ys) == 0:
        return None
    return int(xs[0]), int(ys[0]), int(xs[-1]), int(ys[-1])


def lay_out(n, scale):
    """The picture at `scale` (face pixels per scan pixel) in the middle of a 640x1000 face."""
    rgb8 = (np.clip(n, 0, 1) * 255 + 0.5).astype(np.uint8)
    box_ = ink_box(rgb8)
    x0, y0, x1, y1 = box_
    cx, cy = (x0 + x1 + 1) / 2, (y0 + y1 + 1) / 2
    w, h = OUT_W / scale, OUT_H / scale
    left, top = int(round(cx - w / 2)), int(round(cy - h / 2))
    canvas = Image.new("RGB", (int(round(w)), int(round(h))), (255, 255, 255))
    canvas.paste(Image.fromarray(rgb8), (-left, -top))
    return canvas.resize((OUT_W, OUT_H), Image.LANCZOS)
