# Pending

Planned work, in no particular order.

## Journey
- **Every Journey venue animated**: wind in the trees and awnings, moving water (waves, glints, wakes behind boats), smoke from chimneys, flags, lamps flickering at night, people and carts on the streets. A truly living map, beautiful to look at, that makes play more immersive.

## Tournaments
- **Online knockout brackets**: eight players seeded into a bracket that plays out live, round by round. Offline cups and the online and offline Arena are done; an online bracket needs enough players connected at the same time to fill one without long waits, so it waits for the player base to grow.

## App
- **Mobile versions (Android and iOS)**: card games do very well there; the UI already has a base that adapts to the screen.

## Look and feel
- **Full UI/UX audit of the whole game**: make every screen livelier and animated (transitions, idle motion, parallax, the Journey and the home screen first). The game must be really beautiful.

## Audits
- **Security audit of the whole project**: server (WebSocket input, rate limits, accounts and tokens, room codes, persistence), client (save files, network handling), dependencies (`cargo audit`), CI and release secrets.
- **Optimization and performance audit**: CPU and GPU cost per frame on every screen, texture and art cache use, memory, load times, server tick and match cost, with measurements before and after.
- **Bug-hunting audit of every kind**: rules and scoring (2, 3 and 4 players), online edge cases (disconnects, reconnects, forfeits, timeouts), UI states, saves and progress, localization, window sizes and DPI.
- **Immersion audit**: make the game completely immersive, beautiful, fun and addictive. Review the whole player journey (first launch, tutorial, home, Journey, matches, rewards, online) for feel: sound and music, animation and feedback on every action ("juice"), rhythm of rewards and goals, characters and story, ambience of each venue, and what makes players come back every day.
- **Polish audit**: a final pass over every screen and interaction for finish: alignment, spacing and typography, consistent colors and icons, hover/press states, transitions with no pops or jumps, text that fits in all three languages, loading and empty states, error messages, sound levels, and small details that make the game feel finished and premium.
