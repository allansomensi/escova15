"""Sets the pips of a number card on an exact grid.

The old decks were printed from hand-cut blocks, and the pips of a card stand a little off
their rows and columns. Here each pip, and each ornament between the pips (a flower, a
ribbon), is found as a piece of the picture standing apart from the others, and moved so that
every column has one x and every row one y, mirrored about the middle of the card. A card
whose pips touch or cross (most clubs, the swords of the northern Italian patterns) is left
as it is.

Used by build.py. Needs numpy.
"""
import numpy as np

CELL = 4


def label(mask):
    """Groups of touching cells (8 neighbours) of a 2D mask: (labels, count), 0 for none."""
    h, w = mask.shape
    grid = mask.tolist()
    lab = [[0] * w for _ in range(h)]
    n = 0
    for y0 in range(h):
        row = grid[y0]
        for x0 in range(w):
            if row[x0] and not lab[y0][x0]:
                n += 1
                lab[y0][x0] = n
                stack = [(y0, x0)]
                while stack:
                    y, x = stack.pop()
                    for ny in (y - 1, y, y + 1):
                        if 0 <= ny < h:
                            g, l = grid[ny], lab[ny]
                            for nx in (x - 1, x, x + 1):
                                if 0 <= nx < w and g[nx] and not l[nx]:
                                    l[nx] = n
                                    stack.append((ny, nx))
    return np.array(lab, dtype=np.int32), n


def grown(mask, cells):
    """A mask spread by `cells` in every direction."""
    out = mask.copy()
    for _ in range(cells):
        m = out.copy()
        m[1:] |= out[:-1]
        m[:-1] |= out[1:]
        m[:, 1:] |= out[:, :-1]
        m[:, :-1] |= out[:, 1:]
        out = m
    return out


def spread(lab):
    """A map of labels grown by one cell: a free cell takes the label of a neighbour."""
    out = lab.copy()
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            if dy == 0 and dx == 0:
                continue
            moved = np.zeros_like(lab)
            h, w = lab.shape
            moved[max(dy, 0):h + min(dy, 0), max(dx, 0):w + min(dx, 0)] = lab[max(-dy, 0):h + min(-dy, 0), max(-dx, 0):w + min(-dx, 0)]
            out = np.where(out == 0, moved, out)
    return out


def pieces(art, value, hold=10):
    """The pieces of a number card: (cells, pieces), `cells` giving every cell of the picture
    the number of its piece (0: paper) and each piece its number, its class (0: the pips; 1,
    2…: ornaments, by size) and the middle of its box, in pixels. A small mark within `hold`
    cells of a piece belongs to it. No pieces when the pips do not stand apart."""
    ink = art.min(2) < 215
    h, w = ink.shape
    hh, ww = -(-h // CELL), -(-w // CELL)
    pad = np.zeros((hh * CELL, ww * CELL), bool)
    pad[:h, :w] = ink
    low = pad.reshape(hh, CELL, ww, CELL).any((1, 3))
    lab, n = label(low)
    if n < value:
        return lab, []
    size = np.bincount(lab.ravel(), minlength=n + 1)
    size[0] = 0
    order = [int(i) for i in np.argsort(size)[::-1] if size[i] >= 0.02 * size.max()]
    # classes of pieces of one size
    classes = [[order[0]]]
    for i in order[1:]:
        if size[i] >= 0.6 * size[classes[-1][-1]]:
            classes[-1].append(i)
        else:
            classes.append([i])
    pips = max(classes, key=lambda c: (len(c), size[c[0]]))
    if len(pips) not in (value - 1, value) or len(pips) < 2:
        return lab, []
    floor = 0.2 * size[pips[-1]]
    classes = [c for c in classes if size[c[0]] >= floor]
    classes.remove(pips)
    classes.insert(0, pips)
    kind = {i: k for k, c in enumerate(classes) for i in c}
    # the small marks around a piece go with it
    owner = np.zeros(n + 1, np.int32)
    for i in kind:
        owner[i] = i
    whole = owner[lab]
    reach = whole
    for _ in range(hold):
        reach = spread(reach)
    for i in range(1, n + 1):
        if i not in kind:
            near = reach[lab == i]
            near = near[near > 0]
            owner[i] = int(np.bincount(near).argmax()) if len(near) else i
    cells = owner[lab]
    out = []
    for i in sorted(set(int(o) for o in owner[1:])):
        ys, xs = np.nonzero(lab == i)
        x = (xs.min() + xs.max() + 1) * CELL / 2
        y = (ys.min() + ys.max() + 1) * CELL / 2
        out.append(dict(id=i, kind=kind.get(i), x=float(x), y=float(y)))
    return cells, out


def clusters(values, reach):
    """Indices of `values` grouped where they stand within `reach` of their neighbour."""
    order = sorted(range(len(values)), key=lambda i: values[i])
    out = []
    for i in order:
        if out and values[i] - values[out[-1][-1]] <= reach:
            out[-1].append(i)
        else:
            out.append([i])
    return out


def mirrored(means, counts, axis, reach):
    """Where each line of a set of lines goes so that the set mirrors about `axis`: a list of
    places, None for a line with no partner on the other side."""
    place = [None] * len(means)
    for a in sorted(range(len(means)), key=lambda a: abs(means[a] - axis)):
        if place[a] is not None:
            continue
        if abs(means[a] - axis) <= reach / 2:
            place[a] = axis
            continue
        best = None
        for b in range(len(means)):
            if b != a and place[b] is None and counts[b] == counts[a] and (means[a] - axis) * (means[b] - axis) < 0:
                off = abs((means[a] + means[b]) / 2 - axis)
                if off <= reach and (best is None or off < best[0]):
                    best = (off, b)
        if best is not None:
            b = best[1]
            half = abs(means[b] - means[a]) / 2
            place[a] = axis + half * (1 if means[a] > axis else -1)
            place[b] = axis + half * (1 if means[b] > axis else -1)
    return place


def stepped(means, counts, place, reach):
    """The rows of a card that does not mirror top to bottom (a seven: two, one, two, two):
    the rows of several pips evenly spaced, a lone pip half way between its neighbours."""
    full = sorted((g for g in range(len(means)) if counts[g] >= 2), key=lambda g: means[g])
    out = [means[g] if place[g] is None else place[g] for g in range(len(means))]
    if len(full) < 3:
        return [means[g] for g in range(len(means))]
    top, bottom = means[full[0]], means[full[-1]]
    step = (bottom - top) / (len(full) - 1)
    if not all(abs(means[g] - (top + k * step)) <= reach for k, g in enumerate(full)):
        return [means[g] for g in range(len(means))]
    for k, g in enumerate(full):
        out[g] = top + k * step
    for g in range(len(means)):
        if counts[g] < 2:
            above = [out[f] for f in full if means[f] < means[g]]
            below = [out[f] for f in full if means[f] > means[g]]
            out[g] = means[g]
            if above and below and abs((above[-1] + below[0]) / 2 - means[g]) <= 1.6 * reach:
                out[g] = (above[-1] + below[0]) / 2
    return out


def align(art, value, frame_w, frame_h):
    """The picture of a number card with its pieces on an exact grid, and what was moved: a
    list of (class, x, y, dx, dy)."""
    cells, found = pieces(art, value)
    if not found:
        return art, []
    pips = [p for p in found if p["kind"] == 0]
    axis_x = (min(p["x"] for p in pips) + max(p["x"] for p in pips)) / 2
    axis_y = (min(p["y"] for p in pips) + max(p["y"] for p in pips)) / 2
    reach_x, reach_y = 0.035 * frame_w, 0.03 * frame_h
    for p in found:
        p["to"] = [p["x"], p["y"]]
    for kind in sorted(set(p["kind"] for p in found if p["kind"] is not None)):
        members = [p for p in found if p["kind"] == kind]
        if len(members) == 1 and kind > 0:
            # an ornament alone in the middle of the pips: the very middle
            p = members[0]
            if abs(p["x"] - axis_x) <= reach_x and abs(p["y"] - axis_y) <= 0.1 * frame_h:
                p["to"] = [axis_x, axis_y]
            continue
        for k, (key, axis, near, reach) in enumerate((("x", axis_x, 0.025 * frame_w, reach_x), ("y", axis_y, 0.025 * frame_h, reach_y))):
            values = [p[key] for p in members]
            groups = clusters(values, near)
            means = [float(np.mean([values[i] for i in g])) for g in groups]
            counts = [len(g) for g in groups]
            place = mirrored(means, counts, axis, reach)
            if k == 1 and kind == 0 and any(v is None for v in place):
                place = stepped(means, counts, place, reach)
            for g, group in enumerate(groups):
                for i in group:
                    members[i]["to"][k] = means[g] if place[g] is None else place[g]
    out = np.full_like(art, 255)
    h, w = art.shape[:2]
    up = np.repeat(np.repeat(spread(cells), CELL, 0), CELL, 1)[:h, :w]
    moved = []
    for p in found:
        dx, dy = int(round(p["to"][0] - p["x"])), int(round(p["to"][1] - p["y"]))
        if abs(dx) > 0.05 * frame_w or abs(dy) > 0.1 * frame_h:
            dx = dy = 0
        ys, xs = np.nonzero(up == p["id"])
        keep = (ys + dy >= 0) & (ys + dy < h) & (xs + dx >= 0) & (xs + dx < w)
        ys, xs = ys[keep], xs[keep]
        out[ys + dy, xs + dx] = np.minimum(out[ys + dy, xs + dx], art[ys, xs])
        if p["kind"] is not None:
            moved.append((p["kind"], int(p["x"]), int(p["y"]), dx, dy))
    return out, moved
