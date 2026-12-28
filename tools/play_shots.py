#!/usr/bin/env python3
"""Makes the Google Play screenshots: the game's own screens, each under a line that says what
it shows, in every language (docs/store/play/<language>/).

    cargo build --release -p escova15
    python3 tools/play_shots.py [--lang pt-BR] [--only 3] [--tablet] [--jobs 3]

Phones: 1920x1080 frames around the game as a wide phone shows it (touch controls). With
--tablet: 2560x1440 around a 16:10 tablet. Needs Pillow, and a display (`xvfb-run` is used
when there is none). The screens come from the hooks in crates/game/src/debug.rs: a fixed
deal, a made-up profile and a fixed clock, so a run gives the same pictures every time.
"""

import argparse
import os
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "store" / "play"
FONTS = ROOT / "assets" / "fonts"
LANGS = {"pt-BR": "pt", "en-US": "en", "es-ES": "es", "it-IT": "it", "fr-FR": "fr"}

MATCH = {"ESCOVA_GO": "practice", "ESCOVA_AUTOPLAY": "1", "ESCOVA_SEED": "21"}

# name, the frame it is taken at, the hooks, and the line in pt, en, es, it, fr
SHOTS = [
    ("escova", 206, MATCH, (
        "Some 15, limpe a mesa e grite escova!",
        "Make 15, clear the table, call scopa!",
        "¡Suma 15, limpia la mesa y canta escoba!",
        "Fai 15, svuota il tavolo e grida scopa!",
        "Faites 15, videz la table, criez scopa !")),
    ("journey", 120, {"ESCOVA_PAGE": "journey"}, (
        "Uma Jornada de Nápoles a Caserta",
        "A Journey from Naples to Caserta",
        "Una Travesía de Nápoles a Caserta",
        "Un Viaggio da Napoli a Caserta",
        "Un Voyage de Naples à Caserte")),
    ("decks", 100, {"ESCOVA_PAGE": "collection"}, (
        "Doze baralhos, dos históricos aos modernos",
        "Twelve decks, from historic to modern",
        "Doce barajas, de las históricas a las modernas",
        "Dodici mazzi, dagli storici ai moderni",
        "Douze jeux de cartes, d'hier et d'aujourd'hui")),
    ("opponents", 100, {"ESCOVA_OVERLAY": "album", "ESCOVA_CLEARED": "31"}, (
        "40 adversários, cada um com seu jeito",
        "40 opponents, each with a personality",
        "40 rivales, cada uno con su carácter",
        "40 avversari, ognuno col suo carattere",
        "40 adversaires, chacun son caractère")),
    ("teams", 200, {"ESCOVA_GO": "team", "ESCOVA_AUTOPLAY": "1", "ESCOVA_SEED": "7", "ESCOVA_TABLE": "1", "ESCOVA_DECK": "5"}, (
        "Um contra um, em trio ou em duplas",
        "One on one, three players or in pairs",
        "Uno contra uno, a tres o por parejas",
        "Uno contro uno, in tre o a coppie",
        "En duel, à trois ou par équipes")),
    ("score", 1385, MATCH | {"ESCOVA_TABLE": "2", "ESCOVA_DECK": "1"}, (
        "Cada ponto da rodada, explicado",
        "Every point of the round, explained",
        "Cada punto de la ronda, explicado",
        "Ogni punto della mano, spiegato",
        "Chaque point de la manche, expliqué")),
    ("leagues", 80, {"ESCOVA_OVERLAY": "leagues"}, (
        "Suba sete ligas jogando online",
        "Climb seven leagues online",
        "Sube siete ligas jugando en línea",
        "Scala sette leghe giocando online",
        "Gravissez sept ligues en ligne")),
    ("event", 80, {"ESCOVA_OVERLAY": "event"}, (
        "Um evento novo toda semana",
        "A new event every week",
        "Un evento nuevo cada semana",
        "Un evento nuovo ogni settimana",
        "Un nouvel événement chaque semaine")),
]


def capture(lang: str, shot: tuple, window: tuple[int, int], dpi: int, to: Path) -> None:
    """Runs the game to the shot's frame and saves its screen at `to`."""
    _, frames, hooks, _ = shot
    with tempfile.TemporaryDirectory() as data:
        env = os.environ | {
            "ESCOVA_DATA_DIR": data, "ESCOVA_SERVER": "ws://127.0.0.1:9", "ESCOVA_DEMO": "1",
            "ESCOVA_CLOCK": "2026-12-30T19:30", "ESCOVA_SEED": "7", "ESCOVA_LANG": LANGS[lang],
            "ESCOVA_TOUCH": "1", "ESCOVA_DPI": str(dpi), "ESCOVA_WINDOW": f"{window[0]}x{window[1]}",
            "ESCOVA_SHOT": str(to), "ESCOVA_SHOT_FRAMES": str(frames),
        } | hooks
        run = [str(ROOT / "target" / "release" / "escova15")]
        if "DISPLAY" not in os.environ and shutil.which("xvfb-run"):
            run = ["xvfb-run", "-a", "-s", "-screen 0 3000x2000x24", *run]
        subprocess.run(run, env=env, check=True, timeout=1200, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def backdrop(w: int, h: int) -> Image.Image:
    """The game's dark walnut, lit from above."""
    small = Image.new("RGB", (w // 8, h // 8), (22, 15, 11))
    ImageDraw.Draw(small).ellipse((-w // 40, -h // 10, w // 8 + w // 40, h // 14), fill=(96, 58, 34))
    return small.filter(ImageFilter.GaussianBlur(h / 60)).resize((w, h), Image.Resampling.BICUBIC)


def compose(screen: Image.Image, line: str, size: tuple[int, int], margin: int) -> Image.Image:
    w, h = size
    u = h / 1080
    im = backdrop(w, h)
    draw = ImageDraw.Draw(im)
    sw, sh = screen.size
    x, y = (w - sw) // 2, h - sh - margin
    # the line, as large as fits
    px = int(74 * u)
    while True:
        font = ImageFont.truetype(str(FONTS / "PlayfairDisplay_700Bold.ttf"), px)
        if draw.textlength(line, font=font) <= w - 2 * 90 * u:
            break
        px -= 2
    draw.text((w / 2, y / 2 + 2 * u), line, font=font, fill=(242, 214, 150), anchor="mm")
    # the screen: rounded, on a soft shadow, with a brass edge
    r = int(26 * u)
    quarter = Image.new("L", (w // 4, h // 4), 0)
    ImageDraw.Draw(quarter).rounded_rectangle((x // 4, (y + 10 * u) // 4, (x + sw) // 4, (y + sh + 10 * u) // 4), r // 4, fill=170)
    shadow = quarter.filter(ImageFilter.GaussianBlur(6 * u)).resize((w, h))
    im.paste((0, 0, 0), (0, 0), shadow)
    mask = Image.new("L", (sw * 2, sh * 2), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, sw * 2 - 1, sh * 2 - 1), r * 2, fill=255)
    mask = mask.resize((sw, sh), Image.Resampling.LANCZOS)
    b = round(3 * u)
    edge = Image.new("L", ((sw + 2 * b) * 2, (sh + 2 * b) * 2), 0)
    ImageDraw.Draw(edge).rounded_rectangle((0, 0, edge.width - 1, edge.height - 1), (r + b) * 2, fill=255)
    im.paste((201, 165, 90), (x - b, y - b), edge.resize((sw + 2 * b, sh + 2 * b), Image.Resampling.LANCZOS))
    im.paste(screen, (x, y), mask)
    return im


def make(lang: str, number: int, shot: tuple, tablet: bool) -> Path:
    # the frame, the game's window in it, the screen's density and the room below it
    size, window, dpi, margin = ((2560, 1440), (1888, 1180), 320, 56) if tablet else ((1920, 1080), (1760, 880), 420, 40)
    out = OUT / lang / f"{'tablet' if tablet else 'phone'}-{number:02}-{shot[0]}.jpg"
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        raw = Path(tmp) / "screen.png"
        capture(lang, shot, window, dpi, raw)
        with Image.open(raw) as screen:
            compose(screen.convert("RGB"), shot[3][list(LANGS).index(lang)], size, margin).save(out, quality=93, subsampling=0)
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--lang", choices=LANGS, action="append", help="only this language (repeat for more)")
    ap.add_argument("--only", type=int, action="append", help="only this screenshot, by its number")
    ap.add_argument("--tablet", action="store_true", help="the tablet's set instead of the phone's")
    ap.add_argument("--jobs", type=int, default=3)
    args = ap.parse_args()
    work = [(lang, n, shot, args.tablet) for lang in args.lang or LANGS for n, shot in enumerate(SHOTS, 1) if not args.only or n in args.only]
    with ThreadPoolExecutor(args.jobs) as pool:
        for path in pool.map(lambda a: make(*a), work):
            print(path.relative_to(ROOT))


if __name__ == "__main__":
    main()
