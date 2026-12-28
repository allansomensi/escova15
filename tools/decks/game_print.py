"""The game's classic print of a scanned face (crates/game/src/assets.rs, `print_classic`,
and its test `classic_print_is_clean`), redone with Pillow: used to find how large the
pictures of a deck can be set, and to show a deck as the game will print it."""
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H = 448, 700
FRAME_AT, FRAME_RULE = 22.0, 3.0
FRAME_INK, NUMBER_INK = (0x3D, 0x39, 0x33), (0x1D, 0x19, 0x16)
FONT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "assets", "fonts", "SourceSans3_700Bold.ttf")
SQUEEZE = 0.86
# (art, size, (x, y), stroke) as escova_art::decks::ScanPrint
PLAIN = (0.88, 0.0, (0.0, 0.0), 0.0)
INDEXED = (0.86, 66.0, (62.5, 78.0), 0.0)
BOLD = (0.82, 84.0, (70.0, 90.0), 1.6)
LOOKS = {"plain": PLAIN, "indexed": INDEXED, "bold": BOLD}


def ink_box(rgb8):
    """The box of a picture as `scan_offset` finds it: the rows and columns with three inked
    pixels or more. (x0, y0, x1, y1), inclusive."""
    inked = rgb8.min(2) < 215
    cols, rows = inked.sum(0), inked.sum(1)
    xs, ys = np.nonzero(cols >= 3)[0], np.nonzero(rows >= 3)[0]
    if len(xs) == 0 or len(ys) == 0:
        return None
    return int(xs[0]), int(ys[0]), int(xs[-1]), int(ys[-1])


def classic_art(face, look, as_laid=False):
    """The white card with the 640x1000 picture `face` set at look's scale, in the middle;
    `as_laid` for a face printed as it lies on its canvas (the pips settle.py sets)."""
    img = face.resize((W, H), Image.BICUBIC)
    aw, ah = round(W * look[0]), round(H * look[0])
    art = img.resize((aw, ah), Image.BICUBIC)
    box = ink_box(np.asarray(art))
    dx = dy = 0.0
    if box and not as_laid:
        dx = (aw - 1) / 2 - (box[0] + box[2]) / 2
        dy = (ah - 1) / 2 - (box[1] + box[3]) / 2
    out = Image.new("RGB", (W, H), (255, 255, 255))
    out.paste(art, (round((W - aw) / 2 + dx), round((H - ah) / 2 + dy)))
    return out


_fonts = {}


def number_mask(value, look):
    """The two numbers of a face as an L mask of the face's size."""
    size, (x, y) = look[1], look[2]
    mask = Image.new("L", (W, H), 0)
    if size <= 0:
        return mask
    ss = 4
    font = _fonts.setdefault(size, ImageFont.truetype(FONT, int(round(size * ss))))
    tmp = Image.new("L", (int(size * ss * 2.2), int(size * ss * 1.6)), 0)
    base = int(size * ss * 1.2)
    ImageDraw.Draw(tmp).text((int(size * ss * 0.3), base), str(value), font=font, fill=255, anchor="ls")
    box = tmp.getbbox()
    glyph = tmp.crop((box[0], 0, box[2], tmp.height))
    gw, gh = max(1, round(glyph.width * SQUEEZE / ss)), max(1, round(glyph.height / ss))
    glyph = glyph.resize((gw, gh), Image.LANCZOS)
    mask.paste(glyph, (round(x - gw / 2), round(y - base / ss)))
    if look[3] > 0:
        # heavier numbers: a stroke around the glyphs, half of it outside them. A whole pixel
        # is taken for it: this drawing of the numbers is not the game's to the pixel
        mask = mask.filter(ImageFilter.MaxFilter(3))
    return Image.fromarray(np.maximum(np.asarray(mask), np.asarray(mask.rotate(180))))


def frame(draw, suit):
    """The frame: its top and bottom rules broken once per suit after coins."""
    x0, y0, x1, y1 = FRAME_AT, FRAME_AT, W - FRAME_AT, H - FRAME_AT
    wd = round(FRAME_RULE)
    pieces = 2 * min(suit, 3) + 1
    step = (x1 - x0) / pieces
    for x in (x0, x1):
        draw.line([(x, y0 - wd / 2 + 0.5), (x, y1 + wd / 2 - 0.5)], fill=FRAME_INK, width=wd)
    for i in range(0, pieces, 2):
        for y in (y0, y1):
            draw.line([(x0 + i * step, y), (x0 + (i + 1) * step, y)], fill=FRAME_INK, width=wd)


def print_classic(face, suit, value, look, as_laid=False):
    out = classic_art(face, look, as_laid)
    frame(ImageDraw.Draw(out), suit)
    out.paste(Image.new("RGB", out.size, NUMBER_INK), (0, 0), number_mask(value, look))
    return out


def clean(face, value, look, as_laid=False):
    """What the game's test asks of a face: the picture clear of the frame and of the
    numbers. None, or what it touches."""
    art = np.asarray(classic_art(face, look, as_laid)).astype(np.int32)
    blank = art.sum(2) // 3 > 200
    edge = int(FRAME_AT + FRAME_RULE / 2) + 8
    near = np.zeros((H, W), bool)
    near[:edge] = near[H - edge :] = True
    near[:, :edge] = near[:, W - edge :] = True
    if not blank[near].all():
        return "frame"
    if look[1] > 0:
        m = np.asarray(number_mask(value, look)) > 40
        grown, p = m.copy(), 6
        grown[p:] |= m[:-p]
        grown[:-p] |= m[p:]
        grown[:, p:] |= m[:, :-p]
        grown[:, :-p] |= m[:, p:]
        if not blank[grown].all():
            return "numbers"
    return None
