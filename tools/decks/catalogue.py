"""The decks these tools restore: where the scans of each are, and what each needs.

Every deck is a public-domain pack published on Wikimedia Commons, one file per card. For
each: `about` and `source` say what it is and where it comes from; `titles` gives, for every
face of the game (<suit>_<rank>, ranks 01 to 07 then 08 page, 09 knight, 10 king), the title
of its file on Commons; `tone` changes how the inks are brought back (restore.TONE); `frame`
says where its printed frame is looked for (restore.FRAME); `dry` lists, for a deck whose
pale washes are laid again (the `wash` of its tone), the boxes of a face where none is;
`specks`
is the size, in cells of four pixels square, up to which marks standing alone are taken for
dirt; `patch` lists
what is painted out of a restored scan, as boxes (x0, y0, x1, y1) in its pixels: the maker's
name and marks, and what the automatic cleaning leaves behind; `mend` lists boxes with a
kind of mark to take out of each and heal over, or a box of plain ground to lay over each
(restore.mend); `turn` names the faces
to turn the other way up, cards that read the same from either end but for a picture in
their middle; `own` names the faces whose
picture fills its frame, each set at its own scale when the deck's is too large for it.
look.py shows a restored scan under a ruled grid, to find the boxes.
"""

SUITS = ["coins", "cups", "swords", "clubs"]


def faces():
    """Every face of the game: (name, suit, value)."""
    return [(f"{SUITS[s]}_{r + 1:02d}", s, r + 1) for s in range(4) for r in range(10)]


def named(pattern, suits, ranks):
    """Titles made of `pattern`, with the deck's own words for the ranks and the suits."""
    return {f"{SUITS[s]}_{r + 1:02d}": pattern.format(rank=ranks[r], suit=suits[s]) for s in range(4) for r in range(10)}


def numbered(pattern, kings):
    """Titles of a pack scanned card by card, each front followed by its back, a suit after
    the other, each from its king down to its page and then from its ace up: `kings` gives
    the number of each suit's king, and `pattern` takes the number as `n`."""
    order = [10, 9, 8, 1, 2, 3, 4, 5, 6, 7]
    return {f"{SUITS[s]}_{rank:02d}": pattern.format(n=kings[s] + 2 * k) for s in range(4) for k, rank in enumerate(order)}


DECKS = {
    # Spanish Catalan pattern, as sold in the west of France for the game of aluette
    "spanish_1860": dict(
        about="Spanish Catalan pattern printed by B. P. Grimaud, Paris, 1860; Bibliothèque nationale de France (Gallica, ark:/12148/btv1b10513825g)",
        source="https://commons.wikimedia.org/wiki/Category:Modern_Spanish_Catalan_deck_-_Grimaud_-_1860",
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
        # the trophy between the coins, with the foot of its quiver upwards
        turn=["coins_04"],
    ),
    # Spanish pattern of the first Fournier pack, with one head to each court
    "spanish_1878": dict(
        about="Spanish pattern printed by Heraclio Fournier, Vitoria, 1878, drawn by Emilio Soubrier and Ignacio Díaz Olano; Fournier Museum of Playing Cards, Álava",
        source="https://commons.wikimedia.org/wiki/Category:Heraclio_Fournier’s_1878_card_deck",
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
            # dirt beside the middle coin
            "coins_05": [(198, 866, 232, 898), (212, 722, 230, 742), (476, 1004, 500, 1028), (255, 895, 270, 915)],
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
    # Italian suits engraved and coloured by hand in Naples, forty cards. (The patches and the
    # mends are those of the twenty scans looked at so far: the clubs, the swords but their
    # six and their king, and the ace of coins.)
    "italian_1827": dict(
        about="Italian-suited pack engraved in 1827, from the collection of Georges Marteau; Bibliothèque nationale de France (Gallica, ark:/12148/btv1b10509186h)",
        source="https://commons.wikimedia.org/wiki/Category:Jeu_de_cartes_à_enseignes_italiennes_-_estampe_-_btv1b10509186h",
        titles=numbered("File:Jeu de cartes à enseignes italiennes - estampe - btv1b10509186h ({n:02d} of 81).jpg", [21, 61, 1, 41]),
        frame=dict(side=(0.02, 0.09), end=(0.018, 0.06)),
        specks=40,
        patch={
            # the left rule of the frame, too worn to be found
            "clubs_01": [(40, 0, 56, 1444)],
            # what of the stamp lies on bare paper
            "clubs_08": [(440, 1354, 560, 1432)],
            "clubs_09": [(448, 1362, 540, 1448)],
            "coins_01": [(430, 1368, 610, 1442)],
            "swords_08": [(546, 1385, 700, 1449), (530, 1400, 546, 1449)],
            "swords_09": [(484, 1200, 566, 1268)],
        },
        mend={
            # the library's stamp: on bare paper its ink is taken out; over a picture, the
            # ground beside it is laid over it
            "clubs_01": [(440, 1270, 580, 1444, "stamp")],
            "clubs_02": [(436, 1250, 572, 1439, "stamp")],
            "clubs_03": [(476, 1280, 608, 1436, "stamp")],
            "clubs_04": [(416, 1270, 548, 1446, "stamp")],
            "clubs_05": [(440, 1270, 572, 1442, "stamp")],
            "clubs_06": [(476, 1270, 616, 1446, "stamp")],
            "clubs_07": [(404, 1270, 540, 1442, "stamp")],
            "clubs_08": [(456, 1318, 546, 1350, (560, 1318, 610, 1350))],
            "clubs_09": [(448, 1336, 534, 1362, (540, 1336, 626, 1362))],
            "clubs_10": [(460, 1320, 580, 1431, "stamp")],
            "coins_01": [(440, 1262, 562, 1300, (566, 1262, 640, 1300)), (444, 1300, 550, 1367, (556, 1300, 636, 1367))],
            "swords_01": [(456, 1270, 588, 1449, "stamp")],
            "swords_02": [(408, 1268, 536, 1449, "stamp")],
            "swords_03": [(476, 1264, 612, 1443, "stamp")],
            "swords_04": [(444, 1268, 580, 1428, "stamp")],
            "swords_05": [(416, 1280, 552, 1444, "stamp")],
            "swords_07": [(424, 1290, 560, 1448, "stamp")],
            "swords_08": [(538, 1348, 612, 1385, (456, 1348, 530, 1385))],
            "swords_09": [(490, 1270, 562, 1300, (408, 1270, 488, 1300)), (490, 1300, 576, 1340, (404, 1300, 488, 1340))],
        },
    ),
}
