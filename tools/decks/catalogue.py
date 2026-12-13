"""The decks these tools restore: where the scans of each are, and what each needs.

Every deck is a public-domain pack published on Wikimedia Commons, one file per card. For
each: `about` and `source` say what it is and where it comes from; `titles` gives, for every
face of the game (<suit>_<rank>, ranks 01 to 07 then 08 page, 09 knight, 10 king), the title
of its file on Commons; `tone` changes how the inks are brought back (restore.TONE), and
`deepen` makes the colours of the cleaned picture stronger (restore.deepen), but for the
lone marks it clears first, which the faces under `fine` keep; `frame`
says where its printed frame is looked for (restore.FRAME); `dry` lists, for a deck whose
pale washes are laid again (the `wash` of its tone), the boxes of a face where none is;
`specks`
is the size, in cells of four pixels square, up to which marks standing alone are taken for
dirt, and `bits` the size up to which a mark that touches nothing is, however near the
picture; `unnumbered` names the faces with no number in their corners, where what lies
there is picture; `patch` lists
what is painted out of a restored scan, as boxes (x0, y0, x1, y1) in its pixels: the maker's
name and marks, and what the automatic cleaning leaves behind; `mend` lists boxes with a
kind of mark to take out of each and heal over, or a box of plain ground to lay over each
(restore.mend); `graft` lists boxes to take from another face of the pack, as (x0, y0, x1,
y1, face, x, y, fade): where the piece begins on that face, and over how many of its last
rows it passes into what was there (restore.graft); `own` names the faces whose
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
    # Italian suits engraved and coloured by hand in Naples, forty cards
    "italian_1827": dict(
        about="Italian-suited pack engraved in 1827, from the collection of Georges Marteau; Bibliothèque nationale de France (Gallica, ark:/12148/btv1b10509186h)",
        source="https://commons.wikimedia.org/wiki/Category:Jeu_de_cartes_à_enseignes_italiennes_-_estampe_-_btv1b10509186h",
        titles=numbered("File:Jeu de cartes à enseignes italiennes - estampe - btv1b10509186h ({n:02d} of 81).jpg", [21, 61, 1, 41]),
        frame=dict(side=(0.02, 0.09), end=(0.018, 0.06)),
        # its yellow, on the coins and the cups above all, is hardly darker than its paper
        tone=dict(wash=0.72),
        # its colours, laid thin by hand, look faded beside the printed inks of the other packs
        deepen=dict(sat=1.42, black=0.07, gamma=1.14, lone=45),
        # the rays around the two faces of the four of cups are fine lines standing alone
        fine=["cups_04"],
        # the page of cups' breeches are white: the yellow there is a stain
        dry={"cups_08": [(340, 850, 625, 1060)]},
        specks=40,
        bits=16,
        # the king's sword reaches the corner, where a tear cuts its point off the blade
        unnumbered=["swords_10"],
        patch={
            # the left rule of the frame, too worn to be found; and, here as on the faces
            # below, dirt beside the picture, each mark looked at
            "clubs_01": [(40, 0, 56, 1444), (546, 174, 566, 194), (26, 858, 46, 878), (22, 1126, 38, 1142), (50, 1298, 66, 1314), (502, 1314, 522, 1334)],
            "clubs_02": [(482, 1358, 498, 1374)],
            "clubs_04": [(438, 1338, 454, 1354)],
            "clubs_05": [(462, 1358, 482, 1378), (486, 1314, 502, 1330)],
            "clubs_06": [(558, 1322, 578, 1338)],
            "clubs_07": [(466, 1354, 482, 1370)],
            "coins_02": [(450, 1362, 466, 1378)],
            "coins_03": [(634, 1310, 654, 1326), (650, 1390, 670, 1410), (662, 1338, 682, 1354)],
            "coins_06": [(538, 1358, 562, 1386)],
            "coins_07": [(534, 1298, 558, 1326), (518, 1362, 534, 1378), (526, 1330, 542, 1346)],
            "cups_04": [(336, 734, 349, 752), (490, 1298, 506, 1314), (446, 1342, 462, 1362)],
            # the library's stamp, on bare paper
            "cups_03": [(540, 1270, 664, 1412)],
            "cups_05": [(420, 1296, 544, 1416)],
            "cups_01": [(546, 1390, 562, 1406)],
            "coins_05": [(500, 1235, 540, 1372), (540, 1330, 625, 1372), (506, 1366, 522, 1382), (534, 1366, 550, 1382), (532, 1228, 546, 1240)],
            "cups_02": [(300, 1290, 396, 1328), (300, 1328, 340, 1404), (340, 1396, 420, 1404), (350, 854, 370, 870)],
            "cups_06": [
                (424, 1268, 544, 1416), (130, 290, 154, 310), (134, 334, 154, 358), (710, 1022, 726, 1038), (726, 1026, 742, 1042),
                (338, 1306, 406, 1334), (538, 1322, 554, 1338), (538, 1366, 562, 1390), (562, 1358, 590, 1386),
            ],
            # and, on the four of coins, what is left of the tax office's stamp
            "coins_04": [(425, 1240, 536, 1396), (300, 410, 650, 720), (400, 330, 560, 410), (378, 374, 406, 406), (358, 402, 378, 418), (556, 368, 598, 410)],
            "coins_08": [(410, 1358, 500, 1392)],
            "coins_09": [(405, 1376, 495, 1410), (834, 1222, 866, 1266)],
            "coins_10": [(452, 1362, 548, 1400)],
            "cups_08": [(478, 1390, 570, 1412), (662, 1170, 678, 1186), (530, 1278, 546, 1294)],
            "cups_09": [(486, 1378, 578, 1400)],
            "cups_10": [(596, 1344, 684, 1402), (630, 1333, 690, 1346)],
            "swords_01": [(266, 790, 282, 806), (318, 890, 334, 906), (526, 1350, 542, 1366), (554, 1350, 570, 1374)],
            "swords_02": [(426, 1330, 442, 1346), (482, 1302, 498, 1318)],
            "swords_03": [
                (378, 346, 414, 378), (330, 402, 346, 418), (202, 750, 218, 770), (546, 1294, 566, 1314), (494, 1338, 510, 1358),
                (522, 1366, 542, 1386), (530, 1334, 546, 1350), (578, 1338, 594, 1354),
            ],
            "swords_04": [(810, 370, 898, 430), (498, 1286, 514, 1302), (502, 1306, 526, 1330), (546, 1342, 562, 1358)],
            "swords_05": [(578, 1186, 658, 1230), (526, 1342, 542, 1358)],
            "swords_06": [(330, 426, 394, 482), (554, 1298, 574, 1314), (566, 1318, 582, 1334)],
            "swords_07": [(470, 1354, 502, 1382), (502, 1334, 518, 1350)],
            # what of the stamp lies on bare paper
            "clubs_08": [(440, 1354, 560, 1432)],
            "clubs_09": [(448, 1362, 540, 1448)],
            "coins_01": [(430, 1368, 610, 1442), (326, 1382, 354, 1402)],
            # and the foxing that stands clear of the cloak
            "swords_08": [(546, 1385, 700, 1449), (530, 1400, 546, 1449), (745, 540, 900, 760), (716, 760, 900, 960)],
            # a stain the yellow was laid on again, and dirt
            "swords_09": [(484, 1200, 562, 1270), (330, 45, 430, 120), (880, 470, 920, 530)],
            # the line of the tear across the corner, and the dirt beside the blade
            "swords_10": [
                (0, 30, 193, 74), (193, 30, 370, 128), (0, 74, 140, 124), (0, 124, 157, 142), (0, 142, 156, 158), (0, 158, 152, 176),
                (0, 176, 149, 200), (0, 200, 146, 224), (0, 224, 142, 256), (0, 256, 138, 285), (0, 285, 131, 320), (0, 320, 127, 362),
                (0, 362, 121, 400), (0, 400, 115, 440), (198, 128, 355, 262), (184, 262, 355, 300),
                # what of the stamp lies on bare paper, and dirt
                (455, 1368, 562, 1412), (830, 1330, 930, 1410),
            ],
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
            # on the rim of the lower coin: the top of that rim, upside down
            "coins_02": [(432, 1282, 520, 1328, (432, 779, 520, 825, "v")), (416, 1328, 528, 1404, "stamp")],
            "coins_03": [(576, 1252, 688, 1396, "stamp")],
            # on the rim of a coin: the other side of that rim, left to right
            "coins_05": [(540, 1240, 596, 1330, (794, 1240, 850, 1330, "h"))],
            "coins_08": [(424, 1282, 476, 1300, (368, 1282, 420, 1300)), (412, 1298, 500, 1358, (324, 1298, 412, 1358))],
            "coins_09": [(408, 1286, 492, 1376, (320, 1286, 404, 1376))],
            "coins_10": [(454, 1318, 546, 1362, (362, 1318, 454, 1362)), (454, 1292, 546, 1320, "bleach")],
            "cups_01": [(452, 1320, 548, 1412, "stamp")],
            # on an end of a cup's foot: the other end, left to right
            "cups_02": [(340, 1328, 410, 1396, (547, 1328, 617, 1396, "h"))],
            "cups_08": [(480, 1318, 566, 1346, (566, 1318, 598, 1346)), (480, 1346, 566, 1390, (392, 1346, 478, 1390))],
            "cups_09": [(492, 1306, 572, 1378, (410, 1306, 490, 1378))],
            "cups_10": [(592, 1310, 684, 1346, "bleach")],
            "coins_06": [(432, 1276, 544, 1408, "stamp")],
            "coins_07": [(436, 1260, 544, 1408, "stamp")],
            "cups_04": [(444, 1296, 556, 1404, "stamp")],
            "swords_01": [(456, 1270, 588, 1449, "stamp")],
            "swords_02": [(408, 1268, 536, 1449, "stamp")],
            "swords_03": [(476, 1264, 612, 1443, "stamp")],
            "swords_04": [(444, 1268, 580, 1428, "stamp")],
            "swords_05": [(416, 1280, 552, 1444, "stamp")],
            "swords_06": [(468, 1272, 584, 1376, "stamp")],
            "swords_07": [(424, 1290, 560, 1448, "stamp")],
            # and the foxing beside the cloak
            "swords_08": [
                (538, 1348, 612, 1385, (456, 1348, 530, 1385)), (722, 540, 900, 700, "rust"), (700, 700, 900, 800, "rust"),
                (688, 800, 900, 870, "rust"), (672, 870, 900, 960, "rust"),
            ],
            "swords_09": [
                (490, 1270, 566, 1300, (408, 1270, 488, 1300)), (490, 1300, 576, 1340, (404, 1300, 488, 1340)),
                (492, 1340, 552, 1352, (424, 1340, 484, 1352)), (556, 1236, 584, 1270, "stamp"),
                (566, 1270, 584, 1300, (584, 1270, 602, 1300, "h")),
            ],
            "swords_10": [(462, 1336, 512, 1368, "stamp")],
        },
        graft={
            # the point of the king's sword, torn off and out of place: the knight's, whose
            # blade is as wide and leans as much
            "swords_10": [(140, 74, 193, 138, "swords_09", 202, 61, 12)],
        },
    ),
}
