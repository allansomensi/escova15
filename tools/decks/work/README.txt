A work folder kept in the branch while a deck is being restored, so that what has been
downloaded survives from one session to the next: Wikimedia Commons turns down most of the
downloads asked from a cloud machine, and what has come through is not easy to get again.
To be removed once the deck is in the game.

italian_1827/scans: 27 of the 40 scans (public domain: Bibliothèque nationale de France,
Gallica ark:/12148/btv1b10509186h; Wikimedia Commons, category "Jeu de cartes à enseignes
italiennes - estampe - btv1b10509186h"). The other 13 are fetched, from a network Commons
serves, by

    DECKS_AGENT="<name>-bot/1.0 (<a way to reach you>) curl/8" python3 tools/decks/fetch.py italian_1827 tools/decks/work/italian_1827

or, with curl alone, by

    sh tools/decks/work/italian_1827/fetch.sh

Only the scans are kept: what build.py writes beside them is ignored.
