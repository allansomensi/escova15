# Pending

Planned work, in no particular order.

## Tournaments
- **Online knockout brackets**: players seeded into a bracket that plays out live, round by round. It needs enough players connected at the same time to fill one without long waits, so it waits for the player base to grow.

## Online
- **Play on the local network (LAN)**: play with people on the same Wi-Fi or network, with no internet and no account. One player hosts the match from the game itself (the `escova-server` crate embedded in the client) and the others find it automatically (local discovery by broadcast/mDNS) or join by typing the host's IP. Same modes as online, works between PC and Android, reconnects if someone drops, and does not count for ranking or online stats. Handle the Windows firewall prompt and explain it to the player.

## App
- **Android on the Google Play Store**: the app is done (see `docs/ANDROID.md`); what is left is the Play Console side: the developer account, the upload key in the repository's secrets, the closed test and the first upload by hand.
- **iOS version**.

## Look and feel
- **Flicker on window resize and DPI change**: `tools/flicker.py` checks recorded runs for flashes (every screen, dialog and transition passes), but a run cannot resize the window or move it between monitors, so those two are not covered yet.
