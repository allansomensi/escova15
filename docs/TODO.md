# Pending

Planned work, in no particular order.

## Rules
- **Every match to 15 points**: 15 is the only target everywhere (practice, online rooms, queues, Journey stages, tournaments), so the target choice goes away. Drop 11, 16, 21 and 31 and rebalance what depended on the target (Journey star goals, quests, achievements). On a tie at the target one more round is played until someone leads: check that the screen explains the extra round. Old saves and practice settings must still load.
- **No more "most sevens" point; only the original primiera**: remove the rule everywhere (scoring, the toggle in practice and online rooms, the room summary, server config, protocol, tests and texts in every language). Old saves and room settings must still load.
  - **Show each player's primiera at the end of every round**: every participant's four primiera cards with their values and total, the winner highlighted, and a clear note when someone is missing a suit and cannot compete.
- **9 or 10 cards per player in 2 vs 2**: let the practice and online room setup choose 3, 9 or 10 cards per deal for doubles. The engine already supports it (`MatchConfig::hand_size`), but both setup screens always send 3.
- **Sopro in the tutorial**: the rule is in the game and in the rules text; the guided first hand does not show it yet.

## Bugs
- **No sound and shaky visuals on some computers**: on some machines the game starts with no audio and with jittery, trembling graphics. On one affected computer the sound came back after closing and reopening the game, so the audio may fail only at startup (device not ready yet, or a race when opening the output).
- **Renaming to a taken name loses the coins**: the profile screen charges the coins, changes the local name and shows "You are now X" before the server answers. When the server refuses (name taken), the coins are not refunded and the local name stays wrong until the next login. Charge and confirm only after the server accepts, or refund on refusal.

## Economy and store
- **Much harder economy**: coins must be earned, not showered. Cut match, level, challenge, achievement and Journey payouts, raise shop prices (above all Epic and Legendary) and the rename price, and make duplicates pay less, so that every purchase is a real goal that takes days of play. Balance it with a simulation of a typical player's earnings per hour and per day, and adjust the existing saves fairly.
- **Card decks in the shop**: buy whole new decks (the card faces, not only the backs), each with its own art style: traditional Italian/Spanish suits, vintage, minimalist, gold-plated and others, including the **pife deck** (the classic Brazilian French-suited deck, with hearts, diamonds, clubs and spades). Rarities and prices like the other items, a preview of every card before buying, and the chosen deck used in every match.

## Tournaments
- **Knockout with 16 players**: four rounds (round of 16, quarterfinals, semifinals, final), with the bracket shown between matches. Today's cups have eight.
- **Arena with 8 players**: everyone plays everyone once, 7 matches each, with a standings table (points per win, tiebreak by match points); the top of the table wins.
- **Online knockout brackets**: players seeded into a bracket that plays out live, round by round. It needs enough players connected at the same time to fill one without long waits, so it waits for the player base to grow.

## Online
- **Play on the local network (LAN)**: play with people on the same Wi-Fi or network, with no internet and no account. One player hosts the match from the game itself (the `escova-server` crate embedded in the client) and the others find it automatically (local discovery by broadcast/mDNS) or join by typing the host's IP. Same modes as online, works between PC and Android, reconnects if someone drops, and does not count for ranking or online stats. Handle the Windows firewall prompt and explain it to the player.

## App
- **Android version on the Google Play Store**: touch controls, an Android build signed for release, and a Play Store listing (like `docs/STORE_LISTING.md` for the Microsoft Store).
- **iOS version**.

## Look and feel
- **No more screen flicker, for good**: some screens still blink. Run an intensive hunt across every screen, overlay, transition, window resize, DPI change and art/text cache rebuild until no frame ever flashes; find the root causes and add a check that catches it again (for example, comparing consecutive frames in automated screenshots).

## Achievements
- **Leaner achievements window**: more compact, less text and less empty space, easy to scan at a glance (progress and reward per achievement, grouped, with the closest ones to finish first).
