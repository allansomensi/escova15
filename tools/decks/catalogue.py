"""The decks these tools restore: where the scans of each are, and what each needs.

Every deck is a public-domain pack published on Wikimedia Commons, one file per card. For
each: `about` and `source` say what it is and where it comes from; `titles` gives, for every
face of the game (<suit>_<rank>, ranks 01 to 07 then 08 page, 09 knight, 10 king), the title
of its file on Commons; `spanish` marks a deck whose courts the game may also number 10, 11
and 12; `tone` changes how the inks are brought back (restore.TONE); `specks`
is the size, in cells of four pixels square, up to which marks standing alone are taken for
dirt; `patch` lists
what is painted out of a restored scan, as boxes (x0, y0, x1, y1) in its pixels: the maker's
name and marks, and what the automatic cleaning leaves behind; `mend` lists boxes with a
kind of mark to take out of each and heal over, or a box of plain ground to lay over each
(restore.mend). look.py shows a restored scan
under a ruled grid, to find the boxes.
"""

SUITS = ["coins", "cups", "swords", "clubs"]


def faces():
    """Every face of the game: (name, suit, value)."""
    return [(f"{SUITS[s]}_{r + 1:02d}", s, r + 1) for s in range(4) for r in range(10)]


def named(pattern, suits, ranks):
    """Titles made of `pattern`, with the deck's own words for the ranks and the suits."""
    return {f"{SUITS[s]}_{r + 1:02d}": pattern.format(rank=ranks[r], suit=suits[s]) for s in range(4) for r in range(10)}


DECKS = {
    # Spanish Catalan pattern, as sold in the west of France for the game of aluette
    "spanish_1860": dict(
        about="Spanish Catalan pattern printed by B. P. Grimaud, Paris, 1860; Bibliothèque nationale de France (Gallica, ark:/12148/btv1b10513825g)",
        source="https://commons.wikimedia.org/wiki/Category:Modern_Spanish_Catalan_deck_-_Grimaud_-_1860",
        spanish=True,
        titles=named(
            "File:Jeu d'Aluette - Grimaud - 1860 - {rank} of {suit}.jpg",
            ["Coins", "Cups", "Swords", "Clubs"],
            ["Ace", "Two", "Three", "Four", "Five", "Six", "Seven", "Jack", "Knight", "King"],
        ),
        patch={
            # the maker's signature
            "cups_04": [(150, 936, 745, 1050), (322, 1050, 400, 1100)],
            # what was left of the corner number, where it touched the robe
            "clubs_10": [(792, 1335, 823, 1417), (770, 1370, 793, 1417)],
        },
    ),
    # Spanish pattern of the first Fournier pack, with one head to each court
    "spanish_1878": dict(
        about="Spanish pattern printed by Heraclio Fournier, Vitoria, 1878, drawn by Emilio Soubrier and Ignacio Díaz Olano; Fournier Museum of Playing Cards, Álava",
        source="https://commons.wikimedia.org/wiki/Category:Heraclio_Fournier’s_1878_card_deck",
        spanish=True,
        titles=named(
            "File:Fournier 1878 - {rank} {suit} (ref. 44470).png",
            ["urrea", "kopa", "ezpata", "bastoia"],
            ["bateko", "biko", "hiruko", "lauko", "bosteko", "seiko", "zazpiko", "txota", "zaldi", "errege"],
        ),
        tone=dict(white0=0.78, white1=0.92, speck=0.12, sat=1.45, black=0.12, gamma=1.15),
        specks=40,
        patch={
            # the ribbon of the prize won at the Paris exhibition, and the letters on the medal
            "coins_01": [(170, 105, 810, 312), (432, 972, 498, 1022)],
            # the maker's name, between the cups
            "cups_04": [(40, 438, 920, 1052), (385, 1052, 562, 1290), (340, 355, 588, 438)],
            # ink blots
            "coins_08": [(552, 112, 574, 136), (615, 124, 655, 162), (225, 115, 240, 130)],
        },
        mend={
            # the rest of the prize: the letters on the plaque
            "coins_01": [(226, 1138, 726, 1246, "odd")],
            # the maker's name, between the coins
            "coins_04": [(90, 400, 870, 1290, "red")],
            # what was left of the corner numbers, on the coin
            "coins_08": [(122, 100, 182, 195, "grey")],
            # and a flake off the robe
            "coins_10": [(124, 85, 190, 185, "grey"), (562, 1032, 620, 1104, (566, 1002, 640, 1030))],
            # a flake off a blade
            "swords_06": [(186, 1052, 224, 1108, "white")],
        },
    ),
}
