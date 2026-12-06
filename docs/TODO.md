# Pending

Planned work, in no particular order.

## Journey
- **Every Journey venue animated**: wind in the trees and awnings, moving water (waves, glints, wakes behind boats), smoke from chimneys, flags, lamps flickering at night, people and carts on the streets. A truly living map, beautiful to look at, that makes play more immersive.
- **Exclusive reward for beating "The Legend"** (last stage): a completely exclusive, premium card back, very beautiful and highly stylized (for example the settebello, the seven of coins). Only obtainable this way.
- **Map secrets**: chests and coins hidden in the scenery, collected by clicking them (part of the living map).

- **Character album**: every Journey opponent you beat joins an album with their portrait, a short story and a catchphrase.
- **Character lines during matches**: Journey characters comment and tease during play, each with their own personality.

## Offline
- **Personal records**: most escovas, fastest win, highest score and best streak, on a records screen.
- **Pause and resume**: close the game in the middle of an offline match and pick it up exactly where it stopped.

## Tournaments
- **Tournaments offline and online**: knockout brackets and arena (play as many matches as you can in a time window, points per win and streak), with trophies on the profile.

## Online
- **Full chat between players**: free text plus emojis, with polished UI/UX (message list, input, unread badge, quick phrases kept), moderation (name/word filter already in the server, rate limit, mute a player).
- **Instant rematch**: a "play again" button against the same opponent at the end of an online match.

## App
- **Quit button**: a way to exit the game from the menu (missing today).
- **Cloud save**: progress tied to the online account, so it carries over to another PC without losing anything.
- **Keyboard and gamepad controls, and accessibility**: high-contrast cards and adjustable text size.
- **Mobile versions (Android and iOS)**: card games do very well there; the UI already has a base that adapts to the screen.
- **Windows notification** when an online match is found while the game is minimized.
- **Auto-update outside the Store** (itch.io and other builds): tell the player when a new version is out.
- **More languages**: Italian (where scopa comes from) and French.

## Releases
- **Builds for every platform on each release**, as Snook Legend does: Windows (MSI and portable EXE), macOS and Linux, attached to the GitHub release, ready for itch.io and other sites (besides the Microsoft Store MSIX).

## Look and feel
- **Full UI/UX audit of the whole game**: make every screen livelier and animated (transitions, idle motion, parallax, the Journey and the home screen first). The game must be really beautiful.

## Audits
- **Security audit of the whole project**: server (WebSocket input, rate limits, accounts and tokens, room codes, persistence), client (save files, network handling), dependencies (`cargo audit`), CI and release secrets.
- **Optimization and performance audit**: CPU and GPU cost per frame on every screen, texture and art cache use, memory, load times, server tick and match cost, with measurements before and after.
- **Bug-hunting audit of every kind**: rules and scoring (2, 3 and 4 players), online edge cases (disconnects, reconnects, forfeits, timeouts), UI states, saves and progress, localization, window sizes and DPI.
- **Immersion audit**: make the game completely immersive, beautiful, fun and addictive. Review the whole player journey (first launch, tutorial, home, Journey, matches, rewards, online) for feel: sound and music, animation and feedback on every action ("juice"), rhythm of rewards and goals, characters and story, ambience of each venue, and what makes players come back every day.
- **Polish audit**: a final pass over every screen and interaction for finish: alignment, spacing and typography, consistent colors and icons, hover/press states, transitions with no pops or jumps, text that fits in all three languages, loading and empty states, error messages, sound levels, and small details that make the game feel finished and premium.
